//! What the audit reads: Discord and the database, all asked together.
use chrono::{NaiveDateTime, TimeDelta};
use runique::{prelude::*, serde::de::DeserializeOwned, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use base::{
    cache::discord_refusals,
    common::{database::db::now, web::response::Failure},
    discord::{
        DiscordError,
        requests::api::as_bot,
        rights::permissions::ADMINISTRATOR,
        server_content::server::{self, Member, Server},
    },
};
use entities_protection::{
    auto_mod_config as auto_mod, dc_detection_sample as sample, member_report as report,
    raid_protection_config as protection,
};
use entities_sanctions::sanction;
use entities_servers::{guild, member_profile as profile};
use guild_core::network::data_server;

/// An administrator who did nothing for this long is dormant.
pub const DORMANT_DAYS: i64 = 90;

/// The reason written for a sanction given without any.
const NO_REASON: &str = "Aucune raison fournie";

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

/// What waits for the staff; `None` for what couldn't be read.
pub struct Waiting {
    /// All the sanctions, and those without a reason.
    pub sanctions: Option<(u64, u64)>,
    /// The double accounts to decide on.
    pub double_accounts: Option<u64>,
    pub reports: Option<u64>,
}

pub struct Read {
    pub server: Server,
    pub members: Vec<Member>,
    /// The bot's own identifier.
    pub bot_id: String,
    /// The lists Discord refuses without the permission to see them.
    pub rules: Option<Vec<AutoModRule>>,
    pub webhooks: Option<Vec<Webhook>>,
    pub invites: Option<Vec<Invite>>,
    pub settings: Option<Settings>,
    pub protection: Option<protection::Model>,
    pub auto_mod: Option<auto_mod::Model>,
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
                protection::Entity::find_by_id(id).one(db),
                auto_mod::Entity::find()
                    .filter(auto_mod::Column::GuildId.eq(id))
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
        let admins: Vec<&str> = admins(&server, &members).map(Member::id).collect();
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
        self.members
            .iter()
            .find(|member| member.id() == self.bot_id)
    }

    pub fn admins(&self) -> impl Iterator<Item = &Member> {
        admins(&self.server, &self.members)
    }
}

/// The people, not the bots, who administer the server.
fn admins<'a>(server: &'a Server, members: &'a [Member]) -> impl Iterator<Item = &'a Member> {
    members
        .iter()
        .filter(move |member| !member.user.bot && server.grants(member, ADMINISTRATOR))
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

async fn waiting(db: &ADb, data_id: &str) -> Waiting {
    let sanctions = || sanction::Entity::find().filter(sanction::Column::GuildId.eq(data_id));
    let without_reason = sanctions().filter(sanction::Column::Reason.is_in(["", NO_REASON]));
    let (sanctions, double_accounts, reports) = tokio::join!(
        async { tokio::try_join!(sanctions().count(db), without_reason.count(db)) },
        sample::Entity::find()
            .filter(sample::Column::GuildId.eq(data_id))
            .filter(sample::Column::Label.is_null())
            .count(db),
        report::Entity::find()
            .filter(report::Column::GuildId.eq(data_id))
            .filter(report::Column::Status.eq("PENDING"))
            .count(db),
    );
    Waiting {
        sanctions: sanctions.ok(),
        double_accounts: double_accounts.ok(),
        reports: reports.ok(),
    }
}
