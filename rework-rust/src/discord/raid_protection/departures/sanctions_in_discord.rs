//! The bans and the kicks given in Discord itself: what the member leaves behind goes away
//! as after a sanction of the bot, which cleans up by itself.
// Bot: sanctionCleanupService.ts, `cleanupAfterDiscordAction`.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use base_discord::{
    DiscordError,
    rights::{permissions::VIEW_AUDIT_LOG, reach::BotReach},
    server_content::{
        audit_log::{self, Kind},
        server,
    },
};
use entities_protection::raid_protection_config::Model;
use entities_sanctions::sanction::SanctionType;
use guild_moderation::applied_sanctions::cleanup;

/// The journal is written a moment after the event.
const WRITTEN_AFTER: Duration = Duration::from_millis(1500);
/// An older entry is about another time.
const JUST_NOW: TimeDelta = TimeDelta::seconds(15);
const LAST_ENTRIES: u8 = 5;

/// Looks for who did it, aside from the events that follow. A departure without an entry
/// is one by choice.
pub fn clean_up(engine: &AEngine, settings: &Model, user_id: String, kind: SanctionType) {
    let chosen = settings
        .sanction_cleanup_types
        .as_deref()
        .unwrap_or_default();
    if !chosen.iter().any(|chosen| chosen == kind.db_value()) {
        return;
    }
    let (db, guild_id) = (engine.db.clone(), settings.guild_id.clone());
    tokio::spawn(async move {
        match is_by_somebody(&guild_id, &user_id, &kind).await {
            Ok(true) => {
                let removed = cleanup::after(&db, &guild_id, &user_id, &kind, false).await;
                let (invitations, messages) = (removed.invitations, removed.messages);
                if invitations + messages > 0 {
                    tracing::info!(guild_id, user_id, invitations, messages, "traces nettoyées");
                }
            }
            Ok(false) => {}
            Err(error) => {
                tracing::warn!(%error, guild_id, user_id, "journal de Discord illisible, rien nettoyé");
            }
        }
    });
}

/// Whether somebody else than the bot just did it.
async fn is_by_somebody(
    guild_id: &str,
    user_id: &str,
    kind: &SanctionType,
) -> Result<bool, DiscordError> {
    if !BotReach::on(guild_id).await?.has(VIEW_AUDIT_LOG) {
        return Ok(false);
    }
    tokio::time::sleep(WRITTEN_AFTER).await;
    let done = match kind {
        SanctionType::Ban => Kind::MemberBanned,
        _ => Kind::MemberKicked,
    };
    let entries = audit_log::last(guild_id, done, LAST_ENTRIES).await?;
    let entry = entries
        .iter()
        .find(|entry| entry.target_id.as_deref() == Some(user_id) && entry.is_within(JUST_NOW));
    let Some(entry) = entry else {
        return Ok(false);
    };
    let bot_id = server::bot_id().await?;
    Ok(entry.user_id.as_deref() != Some(bot_id.as_str()))
}
