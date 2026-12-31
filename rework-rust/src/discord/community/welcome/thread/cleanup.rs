//! The threads nobody writes in any more are removed: archived, Discord keeps them all.
use runique::{prelude::*, urlencoding::encode};

use base_discord::{
    DiscordError, Refusal,
    requests::{api::as_bot, checked_id},
    rights::permissions::MANAGE_THREADS,
    server_content::{
        channel_changes,
        server::{self, kind},
    },
};
use discord_shared::{checks::failures::Failed, server::servers::is_still_served};
use entities_servers::{welcome_thread_config as settings, welcome_thread_created as created};

/// Discord strictly limits how fast threads are removed.
const MOST_REMOVED: usize = 25;
const PAUSE: Duration = Duration::from_secs(1);
const MOST_PAGES: usize = 10;
const LONGEST_HOURS: i32 = 720;
/// The first moment of Discord's identifiers, in milliseconds.
const DISCORD_EPOCH: i64 = 1_420_070_400_000;

#[derive(Deserialize)]
struct Thread {
    id: String,
    #[serde(default)]
    parent_id: Option<String>,
    #[serde(default)]
    owner_id: Option<String>,
    #[serde(default)]
    last_message_id: Option<String>,
    #[serde(default)]
    thread_metadata: Option<Archive>,
}

#[derive(Deserialize)]
struct Archive {
    archive_timestamp: String,
}

#[derive(Deserialize)]
struct Listed {
    threads: Vec<Thread>,
    /// Said of the archived ones only.
    #[serde(default)]
    has_more: bool,
}

impl Thread {
    /// When somebody last wrote in it, else when it was opened: the identifier of a
    /// message, even deleted since, says when it was sent.
    fn last_activity(&self) -> i64 {
        let last = self.last_message_id.as_deref().unwrap_or(&self.id);
        last.parse::<i64>()
            .map_or(i64::MAX, |id| (id >> 22) + DISCORD_EPOCH)
    }
}

pub async fn remove_quiet_threads(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let all = search!(settings::Entity =>
        Enabled eq true, InactivityDeleteEnabled eq true, ChannelId not_null)
    .all(db)
    .await?;
    for saved in &all {
        let guild_id = saved.guild_id.as_str();
        if !is_still_served(guild_id).await {
            continue;
        }
        if let Err(failure) = clean(db, saved).await {
            tracing::error!(%failure, guild_id, "fils d'accueil non purgés");
        }
    }
    Ok(())
}

async fn clean(db: &ADb, saved: &settings::Model) -> Result<(), Failed> {
    let guild_id = saved.guild_id.as_str();
    let Some(channel_id) = saved.channel_id.as_deref() else {
        return Ok(());
    };
    let bot_id = server::bot_id().await.map_err(Refusal::from)?;
    let server = server::server(guild_id).await.map_err(Refusal::from)?;
    let bot = server::member(guild_id, &bot_id)
        .await
        .map_err(Refusal::from)?;
    let Some((server, bot)) = (*server).as_ref().zip((*bot).as_ref()) else {
        return Ok(());
    };
    let is_right = server
        .channel(channel_id)
        .is_some_and(|channel| matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT));
    if !is_right {
        return Ok(());
    }
    if !server.allows(channel_id, bot, MANAGE_THREADS) {
        tracing::warn!(
            guild_id,
            channel_id,
            "« Gérer les fils » manquant, purge ignorée"
        );
        return Ok(());
    }

    let threads = threads_of(guild_id, channel_id, &bot_id).await;
    if threads.is_empty() {
        return Ok(());
    }
    // The bot opens other threads there: only those written when opened are the welcome's.
    let ids: Vec<&str> = threads.iter().map(|thread| thread.id.as_str()).collect();
    let of_welcome: HashSet<String> =
        search!(created::Entity => GuildId eq guild_id, ThreadId in (ids))
            .into_select()
            .select_only()
            .column(created::Column::ThreadId)
            .into_tuple::<String>()
            .all(db)
            .await?
            .into_iter()
            .collect();
    let hours = saved.inactivity_delete_hours.clamp(1, LONGEST_HOURS);
    let quiet_since = Utc::now().timestamp_millis() - i64::from(hours) * 3_600_000;
    let reason = format!("Thread d'accueil inactif depuis plus de {hours}h");
    let mut removed = 0;
    for thread in &threads {
        if !of_welcome.contains(&thread.id) || thread.last_activity() > quiet_since {
            continue;
        }
        if removed >= MOST_REMOVED {
            tracing::info!(
                guild_id,
                "plafond de purge atteint, le reste suivra au prochain passage"
            );
            break;
        }
        let thread_id = thread.id.as_str();
        if let Err(error) = channel_changes::remove(thread_id, &reason).await {
            tracing::warn!(%error, guild_id, thread_id, "fil d'accueil non supprimé");
            continue;
        }
        if let Err(error) = created::Entity::delete_by_id(thread_id).exec(db).await {
            tracing::warn!(%error, guild_id, thread_id, "ligne du fil d'accueil supprimé non effacée");
        }
        removed += 1;
        tokio::time::sleep(PAUSE).await;
    }
    if removed > 0 {
        tracing::info!(guild_id, removed, "fils d'accueil inactifs supprimés");
    }
    Ok(())
}

/// The threads of the channel the bot opened, archived or not. A list Discord doesn't give
/// is left out: the next hour asks for it again.
async fn threads_of(guild_id: &str, channel_id: &str, bot_id: &str) -> Vec<Thread> {
    let mut found: HashMap<String, Thread> = HashMap::new();
    let mut keep = |threads: Vec<Thread>| {
        let own = threads
            .into_iter()
            .filter(|thread| thread.owner_id.as_deref() == Some(bot_id));
        found.extend(own.map(|thread| (thread.id.clone(), thread)));
    };
    match active(guild_id).await {
        Ok(mut threads) => {
            threads.retain(|thread| thread.parent_id.as_deref() == Some(channel_id));
            keep(threads);
        }
        Err(error) => tracing::debug!(%error, channel_id, "fils actifs illisibles"),
    }
    for which in ["public", "private"] {
        let mut before = None;
        for _ in 0..MOST_PAGES {
            let page = match archived(channel_id, which, before.as_deref()).await {
                Ok(page) => page,
                Err(error) => {
                    tracing::debug!(%error, channel_id, which, "fils archivés illisibles");
                    break;
                }
            };
            // From the last one archived to the first.
            let oldest = page.threads.last();
            before = oldest
                .and_then(|thread| thread.thread_metadata.as_ref())
                .map(|archive| archive.archive_timestamp.clone());
            keep(page.threads);
            if !page.has_more || before.is_none() {
                break;
            }
        }
    }
    found.into_values().collect()
}

async fn active(guild_id: &str) -> Result<Vec<Thread>, DiscordError> {
    let path = format!("/guilds/{}/threads/active", checked_id(guild_id)?);
    Ok(as_bot::<Listed>(&path).await?.threads)
}

async fn archived(
    channel_id: &str,
    which: &str,
    before: Option<&str>,
) -> Result<Listed, DiscordError> {
    let before = before.map_or_else(String::new, |before| format!("&before={}", encode(before)));
    let channel_id = checked_id(channel_id)?;
    as_bot(&format!(
        "/channels/{channel_id}/threads/archived/{which}?limit=100{before}"
    ))
    .await
}
