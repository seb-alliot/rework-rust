//! The journals of a server: what happens on Discord, and on its dashboard.
use std::cmp::Reverse;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::access::InGuild;
use base::{common::writing::format::iso_date, discord::server_content::server};
use entities_settings::dashboard_audit_log::{self, Column};

/// What the bot writes as the module of what happens on Discord itself.
const DISCORD_EVENT: &str = "Discord";

/// The latest entries of both journals, Discord's and the dashboard's.
pub async fn latest(db: &ADb, guild_id: &str, overview: bool) -> Result<Vec<Value>, DbErr> {
    let journal = |of_discord: bool, limit: u64| {
        search!(dashboard_audit_log::Entity => GuildId eq guild_id, desc DateIso)
            .filter(if of_discord {
                Column::EventType.eq(DISCORD_EVENT)
            } else {
                Column::EventType.ne(DISCORD_EVENT)
            })
            .limit(limit)
            .all(db)
    };
    let (dashboard, discord) = if overview { (15, 15) } else { (300, 500) };
    let (mut entries, discord) =
        tokio::try_join!(journal(false, dashboard), journal(true, discord))?;
    entries.extend(discord);
    entries.sort_by_key(|entry| Reverse(entry.date_iso));
    Ok(entries
        .into_iter()
        .map(|entry| {
            let source = if entry.event_type == DISCORD_EVENT {
                "discord"
            } else {
                "dashboard"
            };
            json!({
                "id": entry.id,
                "user": entry.user,
                "action": entry.action,
                "context": entry.context,
                "module": entry.module,
                "eventType": entry.event_type,
                "source": source,
                "details": entry.details,
                "dateIso": iso_date(&entry.date_iso),
                "channelId": entry.channel_id,
            })
        })
        .collect())
}

/// The section of the dashboard an entry belongs to.
pub fn section_of(entry: &Value) -> &'static str {
    if entry["source"] == "discord" {
        "logs"
    } else {
        "activity"
    }
}

/// What a member did from the dashboard.
pub struct Entry<'a> {
    pub module: &'a str,
    pub action: &'a str,
    pub details: &'a str,
    /// `Manuel` or `Settings`, as the bot files it.
    pub kind: &'a str,
    /// The channel it is about.
    pub channel_id: Option<&'a str>,
}

pub async fn add(db: &ADb, member: &InGuild, entry: Entry<'_>) -> Result<(), DbErr> {
    let server = server::server(&member.guild_id).await.ok();
    let name = server.as_deref().and_then(Option::as_ref).map_or_else(
        || format!("Serveur {}", member.guild_id),
        |server| server.name.clone(),
    );
    add_in(db, member, &member.guild_id, entry, name).await
}

/// Writes in the journal of the server `guild_id`, about `context`.
async fn add_in(
    db: &ADb,
    member: &InGuild,
    guild_id: &str,
    entry: Entry<'_>,
    context: String,
) -> Result<(), DbErr> {
    let session = &member.session;
    dashboard_audit_log::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        user: Set(format!("{} ({})", session.username, session.user_id)),
        action: Set(entry.action.to_string()),
        context: Set(context),
        module: Set(entry.module.to_string()),
        event_type: Set(entry.kind.to_string()),
        details: Set(entry.details.to_string()),
        channel_id: Set(entry.channel_id.map(str::to_string)),
        ..Default::default()
    }
    .insert(db)
    .await?;
    Ok(())
}

/// The same when what it tells is already done: a journal that can't be written
/// must not make the write look refused.
pub async fn note(db: &ADb, member: &InGuild, entry: Entry<'_>) {
    let action = entry.action;
    if let Err(error) = add(db, member, entry).await {
        tracing::warn!(%error, action, "journal du dashboard non écrit");
    }
}

/// [`note`] of what a member did by hand in `module`.
pub async fn note_by_hand(db: &ADb, member: &InGuild, module: &str, action: &str, details: &str) {
    let entry = Entry {
        module,
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    note(db, member, entry).await;
}

/// [`note`] about `context` instead of the server: the accounts a link holds.
pub async fn note_about(db: &ADb, member: &InGuild, entry: Entry<'_>, context: String) {
    note_in(db, member, &member.guild_id, entry, context).await;
}

/// [`note`] in the journal of another server, `guild_id`, about `context`.
pub async fn note_in(
    db: &ADb,
    member: &InGuild,
    guild_id: &str,
    entry: Entry<'_>,
    context: String,
) {
    let action = entry.action;
    if let Err(error) = add_in(db, member, guild_id, entry, context).await {
        tracing::warn!(%error, action, "journal du dashboard non écrit");
    }
}
