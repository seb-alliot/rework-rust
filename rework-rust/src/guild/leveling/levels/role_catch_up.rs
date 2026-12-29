//! `/leveling/role-resync`: the roles of the levels, given again to the members
//! a new curve moved.
//!
//! What there is to do is kept here until an administrator asks for it, and is
//! forgotten after an hour or when the server restarts: the roles then follow
//! the next gain of experience.
use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use runique::prelude::*;

use crate::{LEVELING, Right, enter_to_change, enter_to_read};
use base_discord::server_content::server;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::is_truthy;
use guild_core::{access::Own, journal};
use guild_progression::levels::reward_roles::{self, RewardRole};

/// The members one change of the curve follows.
pub const MOST_MEMBERS: u64 = 5000;
/// Between two members: Discord slows down who changes roles in bursts.
const PAUSE: Duration = Duration::from_millis(250);
/// Later, what was read says nothing of the server any more.
const KEPT: Duration = Duration::from_secs(60 * 60);

/// A member the new curve gives another level.
pub struct LevelMove {
    pub user_id: String,
    pub from: i64,
    pub to: i64,
}

/// The roles a member must have among those the levels give.
struct RoleMove {
    user_id: String,
    role_ids: Vec<String>,
}

struct Job {
    moves: Arc<[RoleMove]>,
    /// All the roles the levels give.
    managed: Arc<[String]>,
    prepared_at: Instant,
    /// Kept when the job is stopped: it starts again from there.
    done: usize,
    is_running: bool,
    is_stopping: bool,
}

static JOBS: LazyLock<Mutex<HashMap<String, Job>>> = LazyLock::new(Mutex::default);

fn jobs() -> MutexGuard<'static, HashMap<String, Job>> {
    let mut jobs = JOBS.lock().unwrap_or_else(PoisonError::into_inner);
    jobs.retain(|_, job| job.is_running || job.prepared_at.elapsed() <= KEPT);
    jobs
}

/// How far the roles of a server are.
#[derive(Serialize)]
pub struct CatchUpStatus {
    pub pending: usize,
    pub done: usize,
    pub running: bool,
}

pub fn status(guild_id: &str) -> CatchUpStatus {
    let jobs = jobs();
    let job = jobs.get(guild_id);
    CatchUpStatus {
        pending: job.map_or(0, |job| job.moves.len()),
        done: job.map_or(0, |job| job.done),
        running: job.is_some_and(|job| job.is_running),
    }
}

/// Keeps aside the members whose roles change with their level: most of them
/// change level without changing role.
pub fn prepare(guild_id: &str, moves: Vec<LevelMove>, rewards: &[RewardRole], stacks: bool) {
    let moves: Arc<[RoleMove]> = moves
        .into_iter()
        .filter_map(|moved| {
            let after = reward_roles::roles_at(rewards, stacks, moved.to);
            if after == reward_roles::roles_at(rewards, stacks, moved.from) {
                return None;
            }
            Some(RoleMove {
                user_id: moved.user_id,
                role_ids: after.into_iter().map(str::to_string).collect(),
            })
        })
        .collect();

    let mut jobs = jobs();
    // One under way stays: forgotten, it would go on without a way to stop it.
    if jobs.get(guild_id).is_some_and(|job| job.is_running) {
        if !moves.is_empty() {
            tracing::warn!(
                guild_id,
                "rangement de rôles en cours : les membres déplacés cette fois suivront à leur prochain gain d'XP"
            );
        }
    } else if moves.is_empty() {
        jobs.remove(guild_id);
    } else {
        let job = Job {
            moves,
            managed: rewards
                .iter()
                .map(|reward| reward.role_id.clone())
                .collect(),
            prepared_at: Instant::now(),
            done: 0,
            is_running: false,
            is_stopping: false,
        };
        jobs.insert(guild_id.to_string(), job);
    }
}

/// `GET /leveling/role-resync`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    enter_to_read(&engine.db, &member, LEVELING).await?;
    Ok(Json(status(&member.guild_id)).into_response())
}

#[derive(Serialize)]
pub struct StoppedAnswer {
    pub stopped: bool,
    #[serde(flatten)]
    pub status: CatchUpStatus,
}

#[derive(Serialize)]
pub struct StartedAnswer {
    pub started: bool,
    #[serde(flatten)]
    pub status: CatchUpStatus,
}

/// `POST /leveling/role-resync`: gives the roles, or stops with `{ stop: true }`.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_change(db, &member, LEVELING, Right::Configure).await?;
    let guild_id = member.guild_id.as_str();
    if sent.get("stop").is_some_and(is_truthy) {
        let stopped = stop(guild_id);
        let status = status(guild_id);
        return Ok(Json(StoppedAnswer { stopped, status }).into_response());
    }

    let count = start(guild_id);
    if let Some(count) = count {
        journal::note_by_hand(
            db,
            &member,
            "Leveling",
            "Rangement des rôles de niveau",
            &format!("{count} membres à revoir"),
        )
        .await;
    }
    let started = count.is_some();
    let status = status(guild_id);
    Ok(Json(StartedAnswer { started, status }).into_response())
}

/// Stops at the next member; `false` when nothing runs.
fn stop(guild_id: &str) -> bool {
    let mut jobs = jobs();
    let job = jobs.get_mut(guild_id).filter(|job| job.is_running);
    job.map(|job| job.is_stopping = true).is_some()
}

/// Gives the roles aside: some thousands of members take minutes. Tells how many
/// members there are, `None` when there is nothing to start.
fn start(guild_id: &str) -> Option<usize> {
    let mut jobs = jobs();
    let job = jobs.get_mut(guild_id).filter(|job| !job.is_running)?;
    job.is_running = true;
    job.is_stopping = false;
    let (moves, managed, done) = (job.moves.clone(), job.managed.clone(), job.done);
    let count = moves.len();
    let running = Running(guild_id.to_string());
    tokio::spawn(async move { give_roles(running, &moves[done..], &managed).await });
    Some(count)
}

/// A job under way; stopped when dropped, whatever ended it.
struct Running(String);

impl Running {
    fn is_stopping(&self) -> bool {
        jobs().get(&self.0).is_none_or(|job| job.is_stopping)
    }

    fn one_more_done(&self) {
        if let Some(job) = jobs().get_mut(&self.0) {
            job.done += 1;
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let mut jobs = jobs();
        if let Some(job) = jobs.get_mut(&self.0) {
            job.is_running = false;
            job.is_stopping = false;
            if job.done >= job.moves.len() {
                jobs.remove(&self.0);
            }
        }
    }
}

async fn give_roles(running: Running, moves: &[RoleMove], managed: &[String]) {
    let guild_id = running.0.as_str();
    match server::server(guild_id).await {
        Ok(server) if server.is_some() => {}
        Ok(_) => return,
        Err(error) => {
            tracing::warn!(%error, guild_id, "serveur illisible, rôles de niveau inchangés");
            return;
        }
    }
    let managed: Vec<&str> = managed.iter().map(String::as_str).collect();
    tracing::info!(
        guild_id,
        members = moves.len(),
        "rangement des rôles de niveau"
    );
    for moved in moves {
        if running.is_stopping() {
            tracing::info!(guild_id, "rangement des rôles de niveau interrompu");
            return;
        }
        match server::ask_member(guild_id, &moved.user_id).await {
            Ok(Some(member)) => {
                let kept: Vec<&str> = moved.role_ids.iter().map(String::as_str).collect();
                reward_roles::set(guild_id, &member, &kept, &managed).await;
            }
            // Who left the server has no role to change.
            Ok(None) => {}
            Err(error) => {
                let user_id = moved.user_id.as_str();
                tracing::warn!(%error, guild_id, user_id, "membre illisible, rôles inchangés");
            }
        }
        running.one_more_done();
        tokio::time::sleep(PAUSE).await;
    }
    tracing::info!(guild_id, "rangement des rôles de niveau terminé");
}
