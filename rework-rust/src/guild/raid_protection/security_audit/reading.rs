//! What the audit reads: Discord and the database, all asked together.
use chrono::{NaiveDateTime, TimeDelta};
use runique::{prelude::*, serde::de::DeserializeOwned, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use super::waiting::{Waiting, waiting};
use base_cache::discord_refusals;
use base_database::db::now;
use base_discord::{
    DiscordError,
    requests::api::as_bot,
    rights::permissions::ADMINISTRATOR,
    server_content::server::{self, Member, Server},
};
use base_web::response::Failure;
use entities_protection::{auto_mod_config as auto_mod, raid_protection_config as protection};
use entities_servers::{guild, member_profile as profile};
use guild_core::network::data_server;

/// An administrator who did nothing for this long is dormant.
pub const DORMANT_DAYS: i64 = 90;

/// The server's own settings.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
pub struct Settings {
    pub language: Option<String>,
    pub moderator_role_id: Option<String>,
    pub base_staff_role_id: Option<String>,
    pub test_staff_role_id: Option<String>,
    pub honeypot_enabled: bool,
    pub auto_nickname_moderation_enabled: bool,
    pub log_channel_id: Option<String>,
}

/// What the checks read of the protection against raids.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "protection::Entity")]
pub struct Protection {
    pub captcha_enabled: bool,
    pub captcha_mode: String,
    pub anti_raid_enabled: bool,
    pub anti_raid_join_threshold: i32,
    pub anti_raid_join_window_sec: i32,
    pub anti_raid_action: String,
    pub anti_raid_alert_channel_id: Option<String>,
    pub join_lock_kick: bool,
    pub reports_enabled: bool,
    pub tag_role_enabled: bool,
    pub scam_filter_enabled: bool,
    pub scam_filter_action: String,
    pub scam_qr_filter_enabled: bool,
    pub vision_enabled: bool,
    pub invite_guard_enabled: bool,
}

/// What the checks read of the filters of messages.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "auto_mod::Entity")]
pub struct AutoMod {
    pub spam_enabled: bool,
    pub spam_limit: i32,
    pub spam_interval_seconds: i32,
    pub spam_action: String,
    pub links_enabled: bool,
    pub mentions_enabled: bool,
    pub mentions_limit: i32,
    pub custom_words_enabled: bool,
    pub profanity_enabled: bool,
    pub invite_filter_enabled: bool,
    pub anti_bot_enabled: bool,
    pub admin_lock_enabled: bool,
    pub burst_suspend_enabled: bool,
    pub burst_suspend_fast_limit: i32,
    pub burst_suspend_fast_window_sec: i32,
    pub discord_auto_mod_enabled: bool,
}

/// A rule of Discord's own AutoMod.
#[derive(Deserialize)]
pub struct AutoModRule {
    pub enabled: bool,
    pub trigger_type: u8,
}

#[derive(Deserialize)]
pub struct Webhook {
    pub id: String,
    pub name: Option<String>,
    pub channel_id: Option<String>,
}

#[derive(Deserialize)]
pub struct Invite {
    pub code: String,
    #[serde(default)]
    pub inviter: Option<server::User>,
    /// In seconds; 0 for one that never expires.
    #[serde(default)]
    pub max_age: Option<i64>,
    /// 0 for one without a limit.
    #[serde(default)]
    pub max_uses: Option<i64>,
}

pub struct Read {
    pub server: Server,
    pub members: Vec<Member>,
    /// Where the bot is among them, and the people who administer the server.
    bot_at: Option<usize>,
    admins_at: Vec<usize>,
    /// The bot's own identifier.
    pub bot_id: String,
    /// The lists Discord refuses without the permission to see them.
    pub rules: Option<Vec<AutoModRule>>,
    pub webhooks: Option<Vec<Webhook>>,
    pub invites: Option<Vec<Invite>>,
    pub settings: Option<Settings>,
    pub protection: Option<Protection>,
    pub auto_mod: Option<AutoMod>,
    /// The administrators without activity; `None` when it couldn't be read.
    pub dormant: Option<HashSet<String>>,
    pub waiting: Waiting,
}

impl Read {
    /// Everything about `server`; `None` when Discord doesn't give its members.
    pub async fn of(db: &ADb, server: Server) -> Result<Option<Self>, Failure> {
        let id = server.id();
        let (rules_path, webhooks_path, invites_path) = (
            format!("/guilds/{id}/auto-moderation/rules"),
            format!("/guilds/{id}/webhooks"),
            format!("/guilds/{id}/invites"),
        );
        let data_id = data_server(db, id).await;
        let of_discord = async {
            tokio::join!(
                server::ask_members(id),
                server::bot_id(),
                if_allowed(rules_path),
                if_allowed(webhooks_path),
                if_allowed(invites_path),
            )
        };
        let of_database = async {
            tokio::try_join!(
                guild::Entity::find_by_id(id)
                    .into_partial_model::<Settings>()
                    .one(db),
                protection::Entity::find_by_id(id)
                    .into_partial_model::<Protection>()
                    .one(db),
                auto_mod::Entity::find()
                    .filter(auto_mod::Column::GuildId.eq(id))
                    .into_partial_model::<AutoMod>()
                    .one(db),
            )
        };
        let ((members, bot_id, rules, webhooks, invites), stored, waiting) =
            tokio::join!(of_discord, of_database, waiting(db, &data_id));
        let (settings, protection, auto_mod) = stored?;
        let (Ok(members), Ok(bot_id)) = (members, bot_id) else {
            return Ok(None);
        };

        // Known only once the members are.
        let bot_at = members.iter().position(|member| member.id() == bot_id);
        let admins_at = admins_at(&server, &members);
        let admins: Vec<&str> = admins_at.iter().map(|at| members[*at].id()).collect();
        let dormant = match dormant(db, &data_id, &admins).await {
            Ok(dormant) => Some(dormant),
            Err(error) => {
                tracing::debug!(%error, "administrateurs dormants illisibles");
                None
            }
        };
        Ok(Some(Self {
            server,
            members,
            bot_at,
            admins_at,
            bot_id,
            rules,
            webhooks,
            invites,
            settings,
            protection,
            auto_mod,
            dormant,
            waiting,
        }))
    }

    /// The bot among the members.
    pub fn bot(&self) -> Option<&Member> {
        self.members.get(self.bot_at?)
    }

    pub fn admins(&self) -> impl Iterator<Item = &Member> {
        self.admins_at.iter().map(|at| &self.members[*at])
    }
}

/// Where the people, not the bots, who administer the server are among `members`.
fn admins_at(server: &Server, members: &[Member]) -> Vec<usize> {
    let is_admin = |member: &Member| !member.user.bot && server.grants(member, ADMINISTRATOR);
    let places = members.iter().enumerate();
    places
        .filter(|(_, member)| is_admin(member))
        .map(|(at, _)| at)
        .collect()
}

/// What Discord says at `path`; `None` when it doesn't. A refusal is
/// remembered, not to ask again at once.
async fn if_allowed<T: DeserializeOwned>(path: String) -> Option<T> {
    if discord_refusals::is_known(&path) {
        return None;
    }
    match as_bot(&path).await {
        Ok(answer) => Some(answer),
        Err(error) => {
            tracing::debug!(%error, path, "contrôle de l'audit impossible");
            if let DiscordError::Refused(_) = error {
                discord_refusals::remember(path);
            }
            None
        }
    }
}

/// Those of `admins` last seen too long ago: a last message counts before a
/// last visit.
async fn dormant(db: &ADb, data_id: &str, admins: &[&str]) -> Result<HashSet<String>, DbErr> {
    if admins.is_empty() {
        return Ok(HashSet::new());
    }
    let limit = now() - TimeDelta::days(DORMANT_DAYS);
    let rows: Vec<(String, Option<NaiveDateTime>, NaiveDateTime)> = profile::Entity::find()
        .select_only()
        .column(profile::Column::UserId)
        .column(profile::Column::LastMessageAt)
        .column(profile::Column::LastSeenAt)
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::UserId.is_in(admins.iter().copied()))
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .filter(|(_, message, seen)| message.unwrap_or(*seen) < limit)
        .map(|(user_id, ..)| user_id)
        .collect())
}
