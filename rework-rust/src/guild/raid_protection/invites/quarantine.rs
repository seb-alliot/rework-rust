//! `POST /raid-protection/lineage/{user_id}/quarantine`: those a member brought in, given
//! a role that isolates them or silenced for a day. Never banned: who invited somebody
//! proves little, and a person decides for good.
// Bot: inviteLineageService.ts, `quarantineLineage`.
use runique::chrono::TimeDelta;
use runique::{
    prelude::{serde_json::Value, *},
    translation::{current_lang, t, with_lang},
    utils::aliases::ADb,
};

use super::invite_lineage::{DEEPEST, Tree};
use crate::{Doing, answer_of, enter};
use base_database::db::now;
use base_discord::{
    DiscordError,
    members::{roles, sanctions},
    requests::a_few_at_once,
    rights::{
        permissions::{ADMINISTRATOR, MANAGE_MESSAGES, MANAGE_ROLES, MODERATE_MEMBERS},
        reach::{BotReach, by_height, outranks, top_role},
    },
    server_content::server::{self, Member, Server},
};
use base_web::{request::JsonBody, response::Failure};
use entities_measures::member_invite::{Column, Entity};
use guild_core::{
    access::{InGuild, Own},
    journal,
};

const SILENCED_FOR: TimeDelta = TimeDelta::hours(24);
/// The latest arrivals the tree is built from.
const MOST_ARRIVALS: u64 = 50_000;

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

/// Whom to touch and how; everybody they brought in, without a limit.
#[derive(Default)]
pub struct Asked {
    /// Only counted when it is `false`.
    pub is_applied: bool,
    pub deepest: Option<usize>,
    pub since: Option<NaiveDateTime>,
    pub role_id: Option<String>,
}

impl Asked {
    /// `{ dryRun?, maxDepth?, sinceDays?, quarantineRoleId? }`
    fn read(sent: &Value) -> Self {
        let days = sent["sinceDays"].as_f64().filter(|days| *days > 0.0);
        let lasts = days.and_then(|days| TimeDelta::try_milliseconds((days * 86_400_000.0) as i64));
        let deepest = sent["maxDepth"].as_u64();
        let role_id = sent["quarantineRoleId"].as_str();
        Self {
            is_applied: sent["dryRun"].as_bool() == Some(false),
            deepest: deepest.map(|deepest| usize::try_from(deepest).unwrap_or(DEEPEST)),
            since: lasts.and_then(|lasts| now().checked_sub_signed(lasts)),
            role_id: role_id.filter(|id| !id.is_empty()).map(str::to_string),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub user_id: String,
    pub depth: usize,
    pub inviter_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub targets: Vec<Target>,
    pub applied: usize,
    pub skipped: usize,
    pub failed: usize,
    pub dry_run: bool,
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let done = quarantine(&engine, &member, &user_id, Asked::read(&sent)).await?;
    Ok(answer_of("result", done))
}

pub async fn quarantine(
    engine: &AEngine,
    member: &InGuild,
    root_id: &str,
    asked: Asked,
) -> Result<Outcome, Failure> {
    let db = &engine.db;
    enter(db, member, Doing::Writing).await?;
    let guild_id = member.guild_id.as_str();
    let server = server::server(guild_id).await?;
    if server.is_none() {
        let why = t("api.audit_server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let targets = brought_in(db, guild_id, root_id, &asked).await?;
    let mut outcome = Outcome {
        targets,
        applied: 0,
        skipped: 0,
        failed: 0,
        dry_run: !asked.is_applied,
    };
    if outcome.dry_run {
        return Ok(outcome);
    }

    let session = &member.session;
    let (actor_id, name) = (session.user_id.as_str(), session.username.as_str());
    let order = Order {
        guild_id: guild_id.to_string(),
        actor: server::ask_member(guild_id, actor_id).await?,
        actor_id: actor_id.to_string(),
        reach: BotReach::on(guild_id).await?,
        server,
        role_id: asked.role_id,
        reason: format!(
            "Quarantaine de lignage depuis {root_id}, demandée par {name} ({actor_id})"
        ),
    };
    order.check_role()?;
    let targets = outcome.targets.iter();
    let targets = targets.map(|target| target.user_id.clone()).collect();
    // To the end, even when the page is closed meanwhile.
    let work = tokio::spawn(with_lang(current_lang(), order.apply_to(targets)));
    let done = work.await.map_err(|error| {
        tracing::error!(%error, "quarantaine de lignage interrompue");
        let why = t("api.raid_work_broken");
        Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why)
    })?;
    for one in done {
        match one {
            Done::Applied => outcome.applied += 1,
            Done::Skipped => outcome.skipped += 1,
            Done::Failed => outcome.failed += 1,
        }
    }
    let action = format!("Quarantaine de lignage appliquée depuis {root_id}");
    let details = format!(
        "{} appliquée(s), {} ignorée(s), {} échec(s)",
        outcome.applied, outcome.skipped, outcome.failed
    );
    journal::note_by_hand(db, member, "InviteLineage", &action, &details).await;
    Ok(outcome)
}

/// Those `root_id` brought in, directly or not.
async fn brought_in(
    db: &ADb,
    guild_id: &str,
    root_id: &str,
    asked: &Asked,
) -> Result<Vec<Target>, DbErr> {
    type Arrival = (String, Option<String>, NaiveDateTime);

    let rows: Vec<Arrival> = search!(Entity => GuildId eq guild_id, desc JoinedAt)
        .into_select()
        .select_only()
        .columns([Column::UserId, Column::InviterId, Column::JoinedAt])
        .limit(MOST_ARRIVALS)
        .into_tuple()
        .all(db)
        .await?;
    let mut arrivals = Vec::with_capacity(rows.len());
    // Of two arrivals of a member, the oldest counts, as for who invited them.
    let mut joined_at = HashMap::with_capacity(rows.len());
    for (user_id, inviter_id, at) in rows {
        joined_at.insert(user_id.clone(), at);
        arrivals.push((user_id, inviter_id));
    }
    let tree = Tree::of(&arrivals);
    let deepest = asked.deepest.unwrap_or(DEEPEST).min(DEEPEST);
    let found = tree.descendants(root_id, deepest).into_iter();
    let found = found.filter(|found| {
        let since = asked.since;
        since.is_none_or(|since| joined_at.get(found.user_id).is_some_and(|at| *at >= since))
    });
    let targets = found.map(|found| Target {
        user_id: found.user_id.to_string(),
        depth: found.depth,
        inviter_id: found.inviter_id.to_string(),
    });
    Ok(targets.collect())
}

enum Done {
    Applied,
    /// Gone, or not to be touched.
    Skipped,
    Failed,
}

/// Who puts whom in quarantine, and with what.
struct Order {
    guild_id: String,
    server: Arc<Option<Server>>,
    reach: BotReach,
    actor_id: String,
    /// `None` when they are no longer on the server.
    actor: Option<Member>,
    role_id: Option<String>,
    reason: String,
}

impl Order {
    /// The role has to be one that who asks could give, and no administrator's.
    fn check_role(&self) -> Result<(), Failure> {
        let (Some(role_id), Some(server)) = (&self.role_id, (*self.server).as_ref()) else {
            return Ok(());
        };
        let refused = |status, why: &str| Err(Failure::refused(status, &t(why)));
        let role = server.roles.iter().find(|role| role.id == *role_id);
        let Some(role) = role else {
            return refused(StatusCode::NOT_FOUND, "api.bulk_role_unknown");
        };
        if role.grants(ADMINISTRATOR) {
            return refused(StatusCode::FORBIDDEN, "api.bulk_role_administrator");
        }
        let highest = self.actor.as_ref();
        let highest = highest.and_then(|actor| top_role(server, actor));
        if !server.belongs_to(&self.actor_id)
            && highest.is_some_and(|highest| by_height(highest, role).is_le())
        {
            return refused(StatusCode::FORBIDDEN, "api.bulk_role_above_actor");
        }
        if self.reach.has(MANAGE_ROLES) && !self.reach.may_give(role_id) {
            return refused(StatusCode::FORBIDDEN, "api.bulk_role_above_bot");
        }
        Ok(())
    }

    async fn apply_to(self, targets: Vec<String>) -> Vec<Done> {
        const AT_ONCE: usize = 4;

        let order = Arc::new(self);
        let work = targets.into_iter().map(|user_id| {
            let order = Arc::clone(&order);
            async move { order.isolate(&user_id).await }
        });
        a_few_at_once(AT_ONCE, work.collect()).await
    }

    async fn isolate(&self, user_id: &str) -> Done {
        let done = self.try_isolate(user_id).await;
        done.unwrap_or_else(|error| {
            tracing::warn!(%error, user_id, "quarantaine de lignage impossible");
            Done::Failed
        })
    }

    async fn try_isolate(&self, user_id: &str) -> Result<Done, DiscordError> {
        let target = server::ask_member(&self.guild_id, user_id).await?;
        if !target.is_some_and(|target| self.may_touch(&target)) {
            return Ok(Done::Skipped);
        }
        let guild_id = self.guild_id.as_str();
        match &self.role_id {
            Some(role_id) if self.reach.has(MANAGE_ROLES) => {
                roles::give(guild_id, user_id, role_id, &self.reason).await?;
            }
            _ if !self.reach.has(MODERATE_MEMBERS) => return Ok(Done::Skipped),
            _ => {
                let until = now() + SILENCED_FOR;
                sanctions::time_out(guild_id, user_id, Some(until), &self.reason).await?;
            }
        }
        Ok(Done::Applied)
    }

    /// Neither the staff, whom an invitation is no reason to disarm, nor anybody as high
    /// as who asks.
    fn may_touch(&self, target: &Member) -> bool {
        let Some(server) = (*self.server).as_ref() else {
            return false;
        };
        let actor = self.actor.as_ref();
        !server.grants(target, MANAGE_MESSAGES)
            && target.id() != self.actor_id
            && actor.is_none_or(|actor| outranks(server, actor, target))
    }
}
