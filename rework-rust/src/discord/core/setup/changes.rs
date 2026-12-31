//! What the menus and the buttons of the panel write, and what is chosen now.
use runique::{prelude::*, sea_orm::DerivePartialModel};

use base_database::{
    db::{create_or_change, read_column},
    server_part::ServerPart,
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use discord_shared::{language::said, sending::calls::Call};
use entities_servers::{guild, welcome_config as welcome};
use guild_core::{modules::switch::change as switch_module, save};

/// Those offered: Discord takes 25 choices at the most.
pub const TIMEZONES: [&str; 24] = [
    "Europe/Paris",
    "Europe/Brussels",
    "Europe/Zurich",
    "Europe/London",
    "Europe/Lisbon",
    "Europe/Berlin",
    "Europe/Madrid",
    "Europe/Bucharest",
    "Europe/Moscow",
    "Africa/Casablanca",
    "Africa/Dakar",
    "Africa/Abidjan",
    "Indian/Reunion",
    "America/Martinique",
    "America/Toronto",
    "America/New_York",
    "America/Chicago",
    "America/Denver",
    "America/Los_Angeles",
    "America/Sao_Paulo",
    "Asia/Tokyo",
    "Australia/Sydney",
    "Pacific/Noumea",
    "UTC",
];

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct OfServer {
    log_channel_id: Option<String>,
    moderator_role_id: Option<String>,
    sanction_alert_channel_id: Option<String>,
    timezone: String,
    ticket_quota_open_enabled: bool,
}

/// What the server chose for the steps set here.
pub struct Chosen {
    log_channel_id: Option<String>,
    moderator_role_id: Option<String>,
    alert_channel_id: Option<String>,
    welcome_channel_id: Option<String>,
    pub timezone: String,
    pub has_ticket_quotas: bool,
}

impl Chosen {
    pub async fn read(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let welcome_channel = read_column::<welcome::Entity, Option<String>>(
            db,
            welcome::Column::WelcomeChannelId,
            (welcome::Column::GuildId, guild_id),
        );
        let (server, welcome_channel) =
            tokio::try_join!(OfServer::of_server(db, guild_id), welcome_channel)?;
        let server = server.ok_or_else(|| DbErr::RecordNotFound(format!("guild {guild_id}")))?;
        let filled = |id: Option<String>| id.filter(|id| !id.is_empty());
        Ok(Self {
            log_channel_id: filled(server.log_channel_id),
            moderator_role_id: filled(server.moderator_role_id),
            alert_channel_id: filled(server.sanction_alert_channel_id),
            welcome_channel_id: filled(welcome_channel.flatten()),
            timezone: server.timezone,
            has_ticket_quotas: server.ticket_quota_open_enabled,
        })
    }

    /// The channel or the role of the step.
    pub fn identifier(&self, key: &str) -> Option<&str> {
        match key {
            "logs" => self.log_channel_id.as_deref(),
            "moderator-role" => self.moderator_role_id.as_deref(),
            "sanction-alerts" => self.alert_channel_id.as_deref(),
            "welcome" => self.welcome_channel_id.as_deref(),
            _ => None,
        }
    }

    /// What is chosen for the step, as a message shows it.
    pub fn shown(&self, key: &str) -> Option<String> {
        if key == "timezone" {
            return Some(self.timezone.clone()).filter(|zone| !zone.is_empty());
        }
        let sign = if key == "moderator-role" { "@&" } else { "#" };
        self.identifier(key).map(|id| format!("<{sign}{id}>"))
    }
}

/// Writes the choice of a menu. Gives what to tell.
pub async fn choose(
    call: &Call,
    guild_id: &str,
    key: &str,
    value: &str,
) -> Result<String, Failure> {
    let engine = &call.engine;
    let db = &engine.db;
    let value = value.to_owned();
    let refused = || Ok(said(call.lang, "setup_action_failed"));
    let mut changes = guild::ActiveModel::new();
    match key {
        "welcome" => {
            let welcome = welcome::ActiveModel {
                guild_id: Set(guild_id.to_owned()),
                welcome_enabled: Set(true),
                welcome_channel_id: Set(Some(value)),
                ..Default::default()
            };
            create_or_change(db, welcome, &[welcome::Column::GuildId]).await?;
            // The step is only done with its module on.
            switch_module(engine, guild_id, "welcome_goodbye", true).await?;
            return Ok(said(call.lang, "setup_saved"));
        }
        "logs" => changes.log_channel_id = Set(Some(value)),
        "moderator-role" => changes.moderator_role_id = Set(Some(value)),
        "sanction-alerts" => changes.sanction_alert_channel_id = Set(Some(value)),
        "timezone" => {
            // One set from the dashboard is offered too: choosing it again changes nothing.
            if !TIMEZONES.contains(&value.as_str())
                && Chosen::read(db, guild_id).await?.timezone != value
            {
                return refused();
            }
            changes.timezone = Set(value);
        }
        _ => return refused(),
    }
    write(call, guild_id, changes).await
}

/// Does what a button asks. Gives what to tell.
pub async fn act(call: &Call, guild_id: &str, action: &str) -> Result<String, Failure> {
    let engine = &call.engine;
    match action {
        "ticket-quotas" => {
            let had = Chosen::read(&engine.db, guild_id).await?.has_ticket_quotas;
            let mut changes = guild::ActiveModel::new();
            changes.ticket_quota_open_enabled = Set(!had);
            write(call, guild_id, changes).await
        }
        "protection" => {
            for module in ["automod", "raid_protection"] {
                switch_module(engine, guild_id, module, true).await?;
            }
            Ok(said(call.lang, "setup_protection_enabled"))
        }
        _ => Ok(said(call.lang, "setup_action_failed")),
    }
}

async fn write(
    call: &Call,
    guild_id: &str,
    changes: guild::ActiveModel,
) -> Result<String, Failure> {
    save(&call.engine.db, guild_id, changes).await?;
    forget_server_at_once(&call.engine, guild_id).await;
    Ok(said(call.lang, "setup_saved"))
}
