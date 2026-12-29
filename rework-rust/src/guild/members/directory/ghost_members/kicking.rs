//! Kicking those a cleanup confirmed, one after the other, and keeping what came of it.
// Bot: ghostMembersService.ts, `executeGhostPrune`.
use std::time::Duration;

use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use super::{JOURNAL, cleanup::refused, listed::Row, recount::Status, settings::Settings};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_discord::{
    members::sanctions::kick,
    rights::reach::{BotReach, outranks},
    server_content::server::{self, Member},
};
use base_web::response::Failure;
use entities_measures::ghost_prune_run as run;
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, journal, network::data_server};

const KICK_PAUSE: Duration = Duration::from_millis(350);

const DONE: &str = "COMPLETED";
const PARTLY: &str = "PARTIAL";
const FAILED: &str = "FAILED";

/// What a cleanup did.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pruned {
    pub run_id: String,
    pub status: &'static str,
    pub total_targeted: usize,
    pub success_count: usize,
    pub failure_count: usize,
    pub failures: Vec<NotKicked>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotKicked {
    user_id: String,
    username: String,
    error: String,
}

pub(super) struct Cleanup {
    pub engine: AEngine,
    pub asking: InGuild,
    pub reason: String,
    pub targets: Vec<Row>,
}

impl Cleanup {
    /// Writes down that it starts, with the settings of the day; gives its identifier.
    pub async fn open(&self, statuses: &[Status], settings: &Settings) -> Result<String, DbErr> {
        let session = &self.asking.session;
        let statuses = statuses.iter().map(|status| status.name().to_string());
        let row = run::ActiveModel {
            guild_id: Set(self.asking.guild_id.clone()),
            executed_by_id: Set(session.user_id.clone()),
            executed_by_name: Set(format!("{} ({})", session.username, session.user_id)),
            status: Set("RUNNING".to_string()),
            target_statuses: Set(Some(statuses.collect())),
            total_targeted: Set(self.targets.len() as i32),
            reason: Set(Some(self.reason.clone())),
            criteria: Set(Some(json!({
                "inactiveDays": settings.inactive_days,
                "spectatorWindowDays": settings.spectator_window_days,
                "gracePeriodDays": settings.grace_period_days,
                "protectStaff": settings.protect_staff,
                "protectBoosters": settings.protect_boosters,
                "protectedRoleIds": settings.protected_role_ids,
            }))),
            ..Default::default()
        };
        Ok(row.insert(&self.engine.db).await?.id)
    }

    pub async fn run(self, run_id: String) -> Result<Pruned, Failure> {
        let (db, guild_id) = (&self.engine.db, self.asking.guild_id.as_str());
        let mut kicked: Vec<String> = Vec::new();
        let mut failures = Vec::new();
        for target in &self.targets {
            match self.kick_one(&target.user_id).await {
                Ok(()) => kicked.push(target.user_id.clone()),
                Err(error) => failures.push(NotKicked {
                    user_id: target.user_id.clone(),
                    username: target.username.clone(),
                    error: error
                        .said()
                        .unwrap_or_else(|| t("api.ghost_prune_broken").into_owned()),
                }),
            }
            tokio::time::sleep(KICK_PAUSE).await;
        }
        let status = match (kicked.is_empty(), failures.is_empty()) {
            (true, _) => FAILED,
            (false, true) => DONE,
            (false, false) => PARTLY,
        };

        let kept_failures = (!failures.is_empty()).then(|| json!(failures));
        let done = run::ActiveModel {
            id: Set(run_id.clone()),
            status: Set(status.to_string()),
            success_count: Set(kicked.len() as i32),
            failure_count: Set(failures.len() as i32),
            kicked_user_ids: Set(Some(kicked.clone())),
            failures: Set(kept_failures),
            completed_at: Set(Some(now())),
            ..Default::default()
        };
        done.update(db).await?;
        if !kicked.is_empty() {
            let data_id = data_server(db, guild_id).await;
            profile::Entity::update_many()
                .col_expr(profile::Column::GuildLeftAt, Expr::value(now()))
                .col_expr(profile::Column::UpdatedAt, Expr::value(now()))
                .filter(profile::Column::GuildId.eq(data_id))
                .filter(profile::Column::UserId.is_in(kicked.iter().map(String::as_str)))
                .exec(db)
                .await?;
        }

        let (total, successes, errors) = (self.targets.len(), kicked.len(), failures.len());
        let details =
            format!("{successes} membre(s) expulsé(s), {errors} échec(s) sur {total} ciblé(s).");
        let entry = journal::Entry {
            module: JOURNAL,
            action: "Prunage Ghost Members",
            details: &details,
            kind: "Manuel",
            channel_id: None,
        };
        journal::note(db, &self.asking, entry).await;
        forget_server_at_once(&self.engine, guild_id).await;
        Ok(Pruned {
            run_id,
            status,
            total_targeted: total,
            success_count: successes,
            failure_count: errors,
            failures,
        })
    }

    /// Reads the member again, then kicks them when the bot and who asks are above.
    async fn kick_one(&self, user_id: &str) -> Result<(), Failure> {
        let guild_id = self.asking.guild_id.as_str();
        let Some(target) = server::ask_member(guild_id, user_id).await? else {
            return Err(refused(&t("api.ghost_prune_gone")));
        };
        if !BotReach::on(guild_id).await?.may_kick(&target) {
            return Err(refused(&t("api.ghost_prune_out_of_reach")));
        }
        if self.is_above_asking(&target).await? {
            return Err(refused(&t("api.ghost_prune_above_you")));
        }
        Ok(kick(guild_id, user_id, &self.reason).await?)
    }

    /// Whether the member is as high as who asks. An administrator of the bot who isn't on
    /// the server has no role to compare.
    async fn is_above_asking(&self, target: &Member) -> Result<bool, Failure> {
        let guild_id = self.asking.guild_id.as_str();
        let asking_id = self.asking.session.user_id.as_str();
        let (known, asking) = tokio::try_join!(
            server::server(guild_id),
            server::member(guild_id, asking_id)
        )?;
        let Some(known) = (*known).as_ref() else {
            return Err(refused(&t("api.ghost_prune_server_missing")));
        };
        Ok(match (*asking).as_ref() {
            Some(asking) => !outranks(known, asking, target),
            None => target.id() == asking_id,
        })
    }
}
