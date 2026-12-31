//! A channel where the tone rises: slowed down for a while, and shown to the staff.
// Bot: aegisModules.ts, `raiseConflict`.
use runique::{chrono::TimeDelta, prelude::*};

use crate::aegis::{cards, found::Found, slow_modes};
use base_database::db::now;
use base_discord::{
    DiscordError,
    server_content::{
        channel_changes::{ChannelSettings, edit, settings_of},
        server::kind,
    },
};
use entities_protection::aegis_detection::ActiveModel;
use guild_automod::aegis::detections::evidence::capture;
use guild_moderation::bot_texts::said;

/// How many messages show how it came to that.
const CONTEXT: usize = 25;

pub async fn raise(found: &Found<'_>, authors: &[String], count: usize) -> Result<(), DbErr> {
    let Found {
        db,
        job,
        settings,
        lang,
    } = *found;
    let channel_id = job.channel_id.as_str();
    // Taken before the slow mode stops the exchange.
    let evidence = capture(db, &job.guild_id, channel_id, None, CONTEXT).await;
    let previous = slow_down(found).await.unwrap_or_else(|error| {
        tracing::warn!(%error, channel_id, "mode lent AegisAI refusé");
        None
    });
    let minutes = settings.conflict_duration_min;
    let restore_at = previous.map(|_| now() + TimeDelta::minutes(minutes.into()));
    let (action, status) = if previous.is_some() {
        ("SLOWMODE", "AUTO")
    } else {
        ("ALERT", "PENDING")
    };
    let row = ActiveModel {
        kind: Set("CONFLICT".to_string()),
        action: Set(action.to_string()),
        status: Set(status.to_string()),
        previous_slowmode: Set(previous),
        restore_at: Set(restore_at),
        evidence_url: Set(evidence),
        ..found.row()
    };
    let detection = match found.write(row).await {
        Ok(detection) => detection,
        Err(error) => {
            // Nothing would ever lift it.
            if let Some(previous) = previous {
                slow_modes::take_back(channel_id, previous, lang).await;
            }
            return Err(error);
        }
    };
    if previous.is_some() {
        slow_modes::lift_after(db, &detection, minutes);
    }
    let slowed = previous.map(|_| (settings.conflict_slowmode_sec, minutes));
    let body = cards::conflict(&detection, authors, count, slowed, lang);
    let channel = settings.review_channel_id.as_deref();
    cards::post(db, channel, &detection, body, previous.is_some(), lang).await;
    Ok(())
}

/// Gives the wait the channel had, `None` when it wasn't changed: one already longer is
/// left as it is.
async fn slow_down(found: &Found<'_>) -> Result<Option<i32>, DiscordError> {
    let channel_id = found.job.channel_id.as_str();
    let wanted = u32::try_from(found.settings.conflict_slowmode_sec).unwrap_or(0);
    let now = settings_of(channel_id).await?;
    let previous = now.seconds_between_messages.unwrap_or(0);
    if now.kind == Some(kind::ANNOUNCEMENT) || previous >= wanted {
        return Ok(None);
    }
    let slower = ChannelSettings {
        seconds_between_messages: Some(wanted),
        ..Default::default()
    };
    let reason = said(found.lang, "y2_ag_slowmode_audit", &[]);
    edit(channel_id, &slower, &reason).await?;
    Ok(Some(i32::try_from(previous).unwrap_or(0)))
}
