//! The journals of a server: what happens on Discord, and on its dashboard.
use std::cmp::Reverse;

use runique::prelude::*;

use super::access::InGuild;
use base_discord::server_content::server;
use base_writing::format::IsoDate;
use entities_settings::dashboard_audit_log::{self, Column};

/// What the bot writes as the module of what happens on Discord itself.
const DISCORD_EVENT: &str = "Discord";
/// The module of what is done to the staff.
const STAFF: &str = "Staff Management";
const GRADES_READ: u64 = 20;

/// An entry of either journal, as the dashboard lists it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Written {
    id: String,
    user: String,
    pub action: String,
    context: String,
    module: String,
    event_type: String,
    source: &'static str,
    pub details: String,
    pub date_iso: IsoDate,
    channel_id: Option<String>,
}

impl Written {
    /// The section of the dashboard the entry belongs to.
    pub fn section(&self) -> &'static str {
        if self.event_type == DISCORD_EVENT {
            "logs"
        } else {
            "activity"
        }
    }
}

impl From<dashboard_audit_log::Model> for Written {
    fn from(entry: dashboard_audit_log::Model) -> Self {
        Self {
            source: if entry.event_type == DISCORD_EVENT {
                "discord"
            } else {
                "dashboard"
            },
            id: entry.id,
            user: entry.user,
            action: entry.action,
            context: entry.context,
            module: entry.module,
            event_type: entry.event_type,
            details: entry.details,
            date_iso: IsoDate(entry.date_iso),
            channel_id: entry.channel_id,
        }
    }
}

/// The last changes of grade of the account `user_id` in the staff.
pub async fn grades_of(db: &ADb, guild_id: &str, user_id: &str) -> Result<Vec<Written>, DbErr> {
    let entries = search!(dashboard_audit_log::Entity =>
        GuildId eq guild_id,
        Module eq STAFF,
        Action icontains "grade",
        Details contains user_id,
        desc DateIso)
    .limit(GRADES_READ)
    .all(db)
    .await?;
    Ok(entries.into_iter().map(Written::from).collect())
}

/// The latest entries of both journals, Discord's and the dashboard's.
pub async fn latest(db: &ADb, guild_id: &str, overview: bool) -> Result<Vec<Written>, DbErr> {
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
    Ok(entries.into_iter().map(Written::from).collect())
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
    let name = shown_name(&member.guild_id).await;
    add_in(db, member, &member.guild_id, entry, name).await
}

/// The name of the server, as the journal writes it.
async fn shown_name(guild_id: &str) -> String {
    let server = server::server(guild_id).await.ok();
    server.as_deref().and_then(Option::as_ref).map_or_else(
        || format!("Serveur {guild_id}"),
        |server| server.name.clone(),
    )
}

/// Writes in the journal of the server `guild_id`, about `context`.
async fn add_in(
    db: &ADb,
    member: &InGuild,
    guild_id: &str,
    entry: Entry<'_>,
    context: String,
) -> Result<(), DbErr> {
    write(db, guild_id, member.written_name(), entry, context).await
}

/// Writes what `who`, an account or the bot, did on Discord.
pub async fn write(
    db: &ADb,
    guild_id: &str,
    who: String,
    entry: Entry<'_>,
    context: String,
) -> Result<(), DbErr> {
    dashboard_audit_log::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        user: Set(who),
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

/// [`note`] of what `who`, an account or the bot, did on Discord.
pub async fn note_from(db: &ADb, guild_id: &str, who: String, entry: Entry<'_>) {
    let action = entry.action;
    let name = shown_name(guild_id).await;
    if let Err(error) = write(db, guild_id, who, entry, name).await {
        tracing::warn!(%error, guild_id, action, "journal du dashboard non écrit");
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
