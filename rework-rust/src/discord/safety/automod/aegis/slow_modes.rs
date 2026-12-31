//! The slow modes put on the channels where the tone rose, taken back on time.
// Bot: aegisModules.ts, `scheduleRestore`, `restoreSlowmode`, `restoreDueSlowmodes`.
use runique::{prelude::*, translation::Lang};

use base_database::db::now;
use base_discord::server_content::channel_changes::{ChannelSettings, edit};
use discord_shared::{checks::failures::Failed, server::servers};
use entities_protection::aegis_detection::{Entity, Model};
use guild_automod::aegis::detections::slow_mode::lift;
use guild_core::language;
use guild_moderation::bot_texts::said;

/// In time, unless the bot stops meanwhile: [`lift_overdue`] then does it.
pub fn lift_after(db: &ADb, detection: &Model, minutes: i32) {
    let minutes = u64::try_from(minutes).unwrap_or(0);
    let (db, detection) = (db.clone(), detection.clone());
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(minutes * 60)).await;
        end(&db, &detection).await;
    });
}

/// Those whose time came while the bot was away. A server it left keeps its own.
pub async fn lift_overdue(db: &ADb) -> Result<(), Failed> {
    let now = now();
    let due = search!(Entity =>
        Kind eq "CONFLICT",
        RestoredAt isnull,
        RestoreAt lte now,
        asc RestoreAt,
    );
    for detection in due.all(db).await? {
        if servers::is_still_served(&detection.guild_id).await {
            end(db, &detection).await;
        }
    }
    Ok(())
}

async fn end(db: &ADb, detection: &Model) {
    let guild_id = detection.guild_id.as_str();
    let lang = language::spoken_on(db, guild_id).await;
    let reason = said(lang, "y2_ag_slowmode_end", &[]);
    if let Err(error) = lift(db, guild_id, detection, &reason)
        .await
        .map_err(Failed::from)
    {
        tracing::warn!(?error, guild_id, "mode lent AegisAI non levé");
    }
}

/// For a slow mode that nothing remembers.
pub async fn take_back(channel_id: &str, previous: i32, lang: Lang) {
    let settings = ChannelSettings {
        seconds_between_messages: Some(u32::try_from(previous).unwrap_or(0)),
        ..Default::default()
    };
    let reason = said(lang, "y2_ag_slowmode_end", &[]);
    if let Err(error) = edit(channel_id, &settings, &reason).await {
        tracing::warn!(%error, channel_id, "mode lent AegisAI non levé");
    }
}
