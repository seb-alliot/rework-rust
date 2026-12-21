//! The journals of a server: what happens on Discord, and on its dashboard.
use std::cmp::Reverse;

use runique::{prelude::*, utils::aliases::ADb};
use serde_json::{Value, json};

use super::access::InGuild;
use crate::{
    common::format::iso_date,
    discord::server,
    entities::dashboard_audit_log::{self, Column},
};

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

/// Records what the member did from the dashboard, in the channel `channel_id` if
/// it is about one.
pub async fn add(
    db: &ADb,
    member: &InGuild,
    module: &str,
    action: &str,
    details: &str,
    channel_id: Option<&str>,
) -> Result<(), DbErr> {
    let server = server::server(&member.guild_id).await.ok();
    let name = server.as_deref().and_then(Option::as_ref).map_or_else(
        || format!("Serveur {}", member.guild_id),
        |server| server.name.clone(),
    );
    let session = &member.session;
    dashboard_audit_log::ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        user: Set(format!("{} ({})", session.username, session.user_id)),
        action: Set(action.to_string()),
        context: Set(name),
        module: Set(module.to_string()),
        event_type: Set("Manuel".to_string()),
        details: Set(details.to_string()),
        channel_id: Set(channel_id.map(str::to_string)),
        ..Default::default()
    }
    .insert(db)
    .await?;
    Ok(())
}
