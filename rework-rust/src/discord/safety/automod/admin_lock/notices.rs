//! Telling the server what the lock did: its journals, who did it, its owner.
use runique::{aliases::ADb, prelude::tracing, translation::Lang};

use super::{breaker, settings::Settings};
use base_database::db::now;
use base_discord::{
    DiscordError,
    requests::messages::{Embed, Message},
    server_content::server::Server,
};
use base_writing::{format::iso_date, sent_values::cut_text};
use guild_core::staff_server::{self, Alert};
use guild_discord_logs::event_channel::publish;
use guild_moderation::bot_texts::said;
use member_notifications::{
    kinds::{ADMIN_LOCK, Severity},
    sending::{Notice, Ways, send_or_log},
};

const RED: u32 = 0xed4245;
/// Discord refuses a longer field.
const LONGEST_FIELD: usize = 1024;
/// The event of the journals.
const EVENT: &str = "security_admin_lock";
const NAME: &str = "Admin Permission Lock";

/// What was taken back, or should have been.
pub struct Undone {
    /// The name of its title.
    pub title: &'static str,
    pub details: String,
    pub failure: Option<DiscordError>,
}

pub fn red(title: String, description: Option<String>) -> Embed {
    Embed {
        title,
        description,
        color: RED,
        timestamp: iso_date(&now()),
        ..Embed::default()
    }
}

pub fn field(name: String, value: &str, is_inline: bool) -> (String, String, bool) {
    (name, cut_text(value, LONGEST_FIELD).to_string(), is_inline)
}

pub async fn tell(
    db: &ADb,
    server: &Server,
    settings: &Settings,
    lang: Lang,
    actor_id: &str,
    undone: Undone,
) {
    let guild_id = server.id();
    breaker::count(db, server, lang).await;
    let is_failed = undone.failure.is_some();
    match &undone.failure {
        Some(error) => tracing::warn!(%error, guild_id, actor_id, "octroi non annulé"),
        None => tracing::warn!(guild_id, actor_id, "octroi d'administrateur annulé"),
    }
    let text = |key: &str| said(lang, &format!("y1_adminlock_{key}"), &[]);
    let (title, outcome) = if is_failed {
        (text("failed_title"), text("field_failed"))
    } else {
        (said(lang, undone.title, &[]), text("field_reverted"))
    };
    let mut embed = red(title, None);
    embed.fields = vec![
        field(text("field_executor"), &format!("<@{actor_id}>"), true),
        field(text("field_action"), &outcome, true),
        field(text("field_details"), &undone.details, false),
    ];
    tell_staff(db, guild_id, settings, embed).await;

    if !is_failed {
        let values = [("guild", server.name.as_str())];
        let message = said(lang, "y1_adminlock_reverted_dm", &values);
        write_to(db, guild_id, actor_id, &text("reverted_dm_title"), &message).await;
    }
    // Nobody but the owner can make up for a failure.
    if is_failed || !server.belongs_to(actor_id) {
        let values = [("userId", actor_id), ("details", undone.details.as_str())];
        let key = if is_failed {
            "y1_adminlock_failed_owner"
        } else {
            "y1_adminlock_reverted_owner"
        };
        let message = said(lang, key, &values);
        write_to(db, guild_id, server.owner_id(), NAME, &message).await;
    }
}

/// The journal of the server, then that of the staff's own.
pub async fn tell_staff(db: &ADb, guild_id: &str, settings: &Settings, embed: Embed) {
    let chosen = settings.admin_lock_notify_channel_id.as_deref();
    let message = Message::embed(embed.clone());
    publish(db, guild_id, EVENT, chosen, message).await;
    staff_server::tell(db, guild_id, Alert::Moderation, embed).await;
}

/// The journal of the server alone, wherever the lock itself writes.
pub async fn publish_usually(db: &ADb, guild_id: &str, embed: Embed) {
    publish(db, guild_id, EVENT, None, Message::embed(embed)).await;
}

/// The same as `embed`, as a private message to the owner.
pub async fn write_to_owner(db: &ADb, server: &Server, embed: &Embed) {
    let description = embed.description.iter().cloned();
    let fields = embed.fields.iter();
    let fields = fields.map(|(name, value, _)| format!("**{name}** : {value}"));
    let lines: Vec<String> = description.chain(fields).collect();
    let message = lines.join("\n");
    write_to(db, server.id(), server.owner_id(), &embed.title, &message).await;
}

async fn write_to(db: &ADb, guild_id: &str, user_id: &str, title: &str, message: &str) {
    let notice = Notice {
        guild_id,
        user_id,
        kind: &ADMIN_LOCK,
        title,
        message,
        severity: Severity::Critical,
        link: None,
        actor_id: None,
        data: None,
    };
    send_or_log(db, notice, Ways::default()).await;
}
