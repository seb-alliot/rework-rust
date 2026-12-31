//! What the cell is told on Discord, in the channel and to the members its owner
//! chose: who read the cases, and what changed. Who did it and what they did, never
//! what a case holds nor who it is about. Nothing waits for it: an alert lost is
//! logged, and what it tells is already in the journal.
// Bot: wellbeingAlerts.ts, wellbeingAlertPolicy.ts.
use std::sync::LazyLock;

use runique::{prelude::*, translation::Lang};

use crate::{Cell, listed};
use base_discord::{
    requests::messages::{self, Message},
    server_content::{channels, server},
};
use base_web::limits::rate_limiter;
use entities_support::wellbeing_config as config;
use guild_core::language;

pub const BREAK_GLASS: &str = "BREAK_GLASS";
pub const EMERGENCY_READ: &str = "EMERGENCY_READ";
pub const TEAM_READ: &str = "TEAM_READ";
pub const CONFIG_CHANGE: &str = "CONFIG_CHANGE";
pub const UNUSUAL_ACCESS: &str = "UNUSUAL_ACCESS";
pub const DISSOLUTION: &str = "DISSOLUTION";
pub const REPORT: &str = "REPORT";
pub const REMINDER: &str = "REMINDER";
pub const MEMBERSHIP_CHANGE: &str = "MEMBERSHIP_CHANGE";
pub const PURGE_SOON: &str = "PURGE_SOON";
pub const DISTRESS: &str = "DISTRESS";
pub const SANCTION_SIGNAL: &str = "SANCTION_SIGNAL";
const CASE_CHANGE: &str = "CASE_CHANGE";

/// Who loads the list again within a quarter of an hour isn't told of twice.
static READINGS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(1, 15 * 60));

/// Something to tell.
pub struct Alert<'a> {
    pub event: &'static str,
    /// Who did it: they aren't told of it themselves.
    pub actor_id: &'a str,
    pub text: String,
    /// Told in private even when the cell doesn't watch the event.
    pub also_told: Vec<String>,
}

/// The text `name` of the alerts, in French as the bot writes them.
pub fn text_of(name: &str, values: &[(&str, &str)]) -> String {
    let text = Lang::from("fr").get(&format!("bot.x10_wb_{name}"));
    values.iter().fold(text.into_owned(), |text, (key, value)| {
        text.replace(&format!("{{{key}}}"), value)
    })
}

/// How Discord writes the member `user_id`.
pub fn mention(user_id: &str) -> String {
    format!("<@{user_id}>")
}

/// Tells whoever `config` says of the `alert`, without waiting.
pub fn send(db: &ADb, config: &config::Model, alert: Alert<'_>) {
    let is_watched = listed(&config.alert_events)
        .iter()
        .any(|event| event == alert.event);
    let mut told = Vec::new();
    if is_watched {
        told.extend_from_slice(listed(&config.alert_user_ids));
    }
    told.extend(alert.also_told);
    told.retain(|id| !id.is_empty() && id != alert.actor_id);
    let channel_id = config
        .alert_channel_id
        .clone()
        .filter(|id| is_watched && !id.is_empty());
    if channel_id.is_none() && told.is_empty() {
        return;
    }
    let (guild_id, event) = (config.guild_id.clone(), alert.event);
    if matches!(event, TEAM_READ | EMERGENCY_READ)
        && !READINGS.is_allowed(&format!("{guild_id}:{}:{event}", alert.actor_id))
    {
        return;
    }

    let (db, text) = (db.clone(), alert.text);
    tokio::spawn(async move {
        if let Some(channel_id) = channel_id {
            post(&guild_id, &channel_id, &text).await;
        }
        tell_each(&db, &guild_id, told, &text).await;
    });
}

/// Writes in private to some members, out of the alerts the cell chose, without
/// waiting: nothing goes in its channel.
pub fn send_to(db: &ADb, guild_id: &str, user_ids: Vec<String>, text: String) {
    if user_ids.is_empty() {
        return;
    }
    let (db, guild_id) = (db.clone(), guild_id.to_owned());
    tokio::spawn(async move { tell_each(&db, &guild_id, user_ids, &text).await });
}

async fn post(guild_id: &str, channel_id: &str, text: &str) {
    // A channel of another server receives nothing, even written in the database.
    let posted = match channels::to_write_in(guild_id, channel_id).await {
        Ok(Some(channel)) => messages::post(&channel.id, &Message::text(text))
            .await
            .map(|_| ()),
        Ok(None) => {
            tracing::warn!(channel_id, "salon d'alerte de la cellule indisponible");
            return;
        }
        Err(error) => Err(error),
    };
    if let Err(error) = posted {
        tracing::warn!(%error, channel_id, "alerte de la cellule non publiée");
    }
}

async fn tell_each(db: &ADb, guild_id: &str, user_ids: Vec<String>, text: &str) {
    if user_ids.is_empty() {
        return;
    }
    let sent_from = sent_from(db, guild_id).await;
    let mut told = HashSet::new();
    for user_id in user_ids {
        if told.contains(&user_id) {
            continue;
        }
        let sent = messages::tell(&user_id, Message::text(text), &sent_from).await;
        if let Err(refusal) = sent {
            tracing::warn!(%refusal, "message privé de la cellule non remis");
        }
        told.insert(user_id);
    }
}

/// What tells, under a private message, which server it comes from.
pub async fn sent_from(db: &ADb, guild_id: &str) -> String {
    let lang = language::spoken_on(db, guild_id).await;
    let name = server_name(guild_id).await;
    lang.get("bot.y3_patch_sent_from")
        .replace("{server}", &name)
}

/// The name of a server, or its identifier when Discord doesn't give it.
pub async fn server_name(guild_id: &str) -> String {
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    server.map_or_else(
        || format!("Serveur {guild_id}"),
        |server| server.name.clone(),
    )
}

impl Cell {
    /// Tells the cell of what the member just did; a server without a cell has nobody
    /// to tell.
    pub(crate) fn tell(&self, db: &ADb, event: &'static str, text: String, also_told: Vec<String>) {
        let Some(config) = &self.config else {
            return;
        };
        let alert = Alert {
            event,
            actor_id: self.user_id(),
            text,
            also_told,
        };
        send(db, config, alert);
    }

    /// Tells that the member `action` a case: « créé », « modifié »…
    pub(crate) fn tell_case_change(&self, db: &ADb, action: &str, also_told: Vec<String>) {
        let text = case_change(action, self.user_id());
        self.tell(db, CASE_CHANGE, text, also_told);
    }
}

fn case_change(action: &str, actor_id: &str) -> String {
    let actor = mention(actor_id);
    text_of(
        "alert_case_change",
        &[("action", action), ("actor", &actor)],
    )
}

/// The same told to the cell of another server, set as `config` says.
pub(crate) fn tell_other_cell(
    db: &ADb,
    config: &config::Model,
    actor_id: &str,
    action: &str,
    also_told: Vec<String>,
) {
    let alert = Alert {
        event: CASE_CHANGE,
        actor_id,
        text: case_change(action, actor_id),
        also_told,
    };
    send(db, config, alert);
}
