//! `/ranked/tier-roles/sync`: gives each ranked member the role of their tier. A member
//! only gets it by themselves at their next points.
//!
//! How far it is is kept here, and what it did for an hour after its end.
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use runique::prelude::*;

use super::{
    on_member::{Outcome, TierRoles},
    reasons,
};
use crate::{Doing, enter, ladder};
use base_database::ranked_settings;
use base_discord::{
    rights::{permissions::MANAGE_ROLES, reach::BotReach},
    server_content::server,
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::is_truthy;
use entities_progression::ranked_member::{Column, Entity};
use guild_core::{access::Own, network::data_server_of};

/// After a member whose roles changed: Discord slows down who changes them in bursts.
const PAUSE_AFTER_CHANGE: Duration = Duration::from_millis(1100);
const PAUSE: Duration = Duration::from_millis(60);
/// The members one query names: a query only takes so many values.
const READ_AT_ONCE: usize = 10_000;
/// Later, what was done says nothing of the server any more.
const KEPT: Duration = Duration::from_secs(60 * 60);

struct Job {
    pending: usize,
    done: usize,
    updated: usize,
    failed: usize,
    is_stopping: bool,
    /// `None` while it runs.
    ended_at: Option<Instant>,
}

static JOBS: LazyLock<Mutex<HashMap<String, Job>>> = LazyLock::new(Mutex::default);

fn jobs() -> MutexGuard<'static, HashMap<String, Job>> {
    let mut jobs = JOBS.lock().unwrap_or_else(PoisonError::into_inner);
    jobs.retain(|_, job| job.ended_at.is_none_or(|at| at.elapsed() <= KEPT));
    jobs
}

/// How far the roles of a server are, or how it went.
#[derive(Default, Serialize)]
pub struct CatchUpStatus {
    pub pending: usize,
    pub done: usize,
    pub updated: usize,
    /// The members Discord refused a change for.
    pub failed: usize,
    pub running: bool,
}

pub fn status(guild_id: &str) -> CatchUpStatus {
    jobs()
        .get(guild_id)
        .map_or_else(CatchUpStatus::default, |job| CatchUpStatus {
            pending: job.pending,
            done: job.done,
            updated: job.updated,
            failed: job.failed,
            running: job.ended_at.is_none(),
        })
}

/// `GET /ranked/tier-roles/sync`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Reading).await?;
    Ok(Json(status(&member.guild_id)).into_response())
}

#[derive(Serialize)]
pub struct StartedAnswer {
    pub started: bool,
    pub error: Option<&'static str>,
    #[serde(flatten)]
    pub status: CatchUpStatus,
}

/// `POST /ranked/tier-roles/sync`: starts giving the roles, or stops with
/// `{ stop: true }`.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let guild_id = member.guild_id.as_str();
    if sent.get("stop").is_some_and(is_truthy) {
        if let Some(job) = jobs().get_mut(guild_id) {
            job.is_stopping = true;
        }
        return Ok(Json(status(guild_id)).into_response());
    }
    let started = start(db, guild_id, None).await?;
    let answer = StartedAnswer {
        started: matches!(started, Started::Now),
        error: match started {
            Started::Not(why) => Some(why),
            Started::Now | Started::Before => None,
        },
        status: status(guild_id),
    };
    Ok(Json(answer).into_response())
}

pub enum Started {
    Now,
    /// It ran already.
    Before,
    /// Why there is nothing to give.
    Not(&'static str),
}

/// The members to go through and their points, those with the most first.
async fn ranked(
    db: &ADb,
    data_id: &str,
    among: Option<&HashSet<String>>,
) -> Result<Vec<(String, i32)>, DbErr> {
    let of_server = Entity::find()
        .select_only()
        .columns([Column::UserId, Column::Rp])
        .filter(Column::GuildId.eq(data_id));
    let Some(among) = among else {
        return of_server
            .filter(Column::Rp.gt(0))
            .order_by_desc(Column::Rp)
            .into_tuple()
            .all(db)
            .await;
    };
    let among: Vec<&str> = among.iter().map(String::as_str).collect();
    let mut members: Vec<(String, i32)> = Vec::with_capacity(among.len());
    for batch in among.chunks(READ_AT_ONCE) {
        let read: Vec<(String, i32)> = of_server
            .clone()
            .filter(Column::UserId.is_in(batch.iter().copied()))
            .into_tuple()
            .all(db)
            .await?;
        members.extend(read);
    }
    members.sort_unstable_by_key(|(_, points)| std::cmp::Reverse(*points));
    Ok(members)
}

/// Starts giving the roles to all the ranked members, or to `among` alone, whatever
/// their points.
pub async fn start(
    db: &ADb,
    guild_id: &str,
    among: Option<&HashSet<String>>,
) -> Result<Started, Failure> {
    if status(guild_id).running {
        return Ok(Started::Before);
    }
    let data_id = data_server_of(db, guild_id, Entity).await;
    let settings = ranked_settings::settings(db, &data_id).await?;
    if !settings
        .as_ref()
        .is_some_and(|settings| settings.tier_roles_enabled)
    {
        return Ok(Started::Not(reasons::TURNED_OFF));
    }
    let Some(roles) = TierRoles::given(db, guild_id, settings.as_ref()).await? else {
        return Ok(Started::Not(reasons::NO_ROLE));
    };
    if server::server(guild_id).await?.is_none() {
        return Ok(Started::Not(reasons::NO_SERVER));
    }
    if !BotReach::on(guild_id).await?.has(MANAGE_ROLES) {
        return Ok(Started::Not(reasons::NO_RIGHT));
    }

    let members = ranked(db, &data_id, among).await?;
    if members.is_empty() {
        return Ok(Started::Not(reasons::NOBODY));
    }
    let tiers = ladder::in_force(settings.as_ref());
    let members: Vec<(String, String)> = members
        .into_iter()
        .map(|(user_id, points)| {
            let tier = ladder::place_on_ladder(i64::from(points), &tiers).tier;
            (user_id, tier.key.clone())
        })
        .collect();

    let Some(running) = Running::start(guild_id, members.len()) else {
        return Ok(Started::Before);
    };
    tokio::spawn(async move { give_roles(running, &members, &roles).await });
    Ok(Started::Now)
}

/// A job under way; over when dropped, whatever ended it.
struct Running(String);

impl Running {
    /// `None` when another one started meanwhile.
    fn start(guild_id: &str, pending: usize) -> Option<Self> {
        let mut jobs = jobs();
        if jobs.get(guild_id).is_some_and(|job| job.ended_at.is_none()) {
            return None;
        }
        let job = Job {
            pending,
            done: 0,
            updated: 0,
            failed: 0,
            is_stopping: false,
            ended_at: None,
        };
        jobs.insert(guild_id.to_string(), job);
        Some(Self(guild_id.to_string()))
    }

    fn is_stopping(&self) -> bool {
        jobs().get(&self.0).is_none_or(|job| job.is_stopping)
    }

    fn one_more_done(&self, outcome: Outcome) {
        if let Some(job) = jobs().get_mut(&self.0) {
            job.done += 1;
            job.updated += usize::from(outcome == Outcome::Changed);
            job.failed += usize::from(outcome == Outcome::Refused);
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(job) = jobs().get_mut(&self.0) {
            job.ended_at = Some(Instant::now());
        }
    }
}

async fn give_roles(running: Running, members: &[(String, String)], roles: &TierRoles) {
    let guild_id = running.0.as_str();
    let count = members.len();
    tracing::info!(guild_id, count, "attribution des rôles de palier");
    for (user_id, tier_key) in members {
        if running.is_stopping() {
            tracing::info!(guild_id, "attribution des rôles de palier interrompue");
            return;
        }
        let outcome = roles.give_or_log(guild_id, user_id, tier_key).await;
        running.one_more_done(outcome);
        tokio::time::sleep(pause_after(outcome)).await;
    }
    tracing::info!(guild_id, "attribution des rôles de palier terminée");
}

/// A member who had the right roles asked nothing but a reading.
pub(crate) fn pause_after(outcome: Outcome) -> Duration {
    match outcome {
        Outcome::Unchanged => PAUSE,
        Outcome::Changed | Outcome::Refused => PAUSE_AFTER_CHANGE,
    }
}
