//! Telling that an event of the ranking starts, then what it gave once it is over, in the
//! channel chosen for it.
use runique::{prelude::*, translation::Lang};

use base_database::db::now;
use base_discord::{
    requests::messages::{self, Message},
    server_content::channels,
};
use base_redis::shared_with_bot::forget_key;
use base_writing::bot_texts::{said, said_with};
use entities_progression::ranked_event::{ActiveModel, Column, Entity, Model, RankedEventStatus};
use guild_core::language;

use super::running_event::key;

const MOST_AT_ONCE: u64 = 100;

/// Starts the events whose time has come, and ends those that are over. What multiplies the
/// points only follows the dates: late, nothing but the announcements waits. They are only
/// sent on the servers that `is_served`.
pub async fn move_on(engine: &AEngine, is_served: fn(&str) -> bool) -> Result<(), DbErr> {
    let (db, now) = (&engine.db, now());
    let starting = search!(Entity =>
        Status in ([RankedEventStatus::Scheduled]), StartsAt lte now, EndsAt gt now)
    .limit(MOST_AT_ONCE)
    .all(db)
    .await?;
    for event in starting {
        let guild_id = event.guild_id.as_str();
        let is_ours = claim(engine, &event, RankedEventStatus::Running).await?;
        if is_ours && is_served(guild_id) {
            tell_start(db, guild_id, &event).await;
        }
    }

    let ending = search!(Entity =>
        Status in ([RankedEventStatus::Scheduled, RankedEventStatus::Running]), EndsAt lte now)
    .limit(MOST_AT_ONCE)
    .all(db)
    .await?;
    for event in ending {
        let guild_id = event.guild_id.as_str();
        let is_ours = claim(engine, &event, RankedEventStatus::Ended).await?;
        if is_ours && is_served(guild_id) {
            tell(db, guild_id, &event, end_of).await;
        }
    }
    Ok(())
}

/// Moves the event to `status`, unless it moved meanwhile: it is told of once.
async fn claim(engine: &AEngine, event: &Model, status: RankedEventStatus) -> Result<bool, DbErr> {
    let claimed = Entity::update_many()
        .set(ActiveModel {
            status: Set(status),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(event.id.as_str()))
        .filter(Column::Status.eq(event.status.clone()))
        .exec(&engine.db)
        .await?;
    forget_key(engine, &key(&event.guild_id)).await;
    Ok(claimed.rows_affected > 0)
}

/// Tells that the event starts, and keeps which message says it.
pub(super) async fn tell_start(db: &ADb, guild_id: &str, event: &Model) {
    let Some(message_id) = tell(db, guild_id, event, start_of).await else {
        return;
    };
    let kept = Entity::update_many()
        .set(ActiveModel {
            announce_message_id: Set(Some(message_id)),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(event.id.as_str()))
        .exec(db)
        .await;
    if let Err(error) = kept {
        tracing::warn!(%error, guild_id, "annonce d'événement de prestige non notée");
    }
}

fn start_of(event: &Model, lang: Lang) -> String {
    let kind = match event.kind.as_str() {
        "MESSAGE_RUSH" => "ranked_event_type_message_rush",
        "REACTION_STORM" => "ranked_event_type_reaction_storm",
        "VOCAL_TIME" => "ranked_event_type_vocal_time",
        _ => "ranked_event_type_custom",
    };
    let values = [
        ("name", event.name.as_str()),
        ("type", &said(lang, kind)),
        ("multiplier", &format!("{:.1}", event.multiplier)),
        (
            "timestamp",
            &format!("<t:{}:R>", event.ends_at.and_utc().timestamp()),
        ),
    ];
    said_with(lang, "ranked_event_started", &values)
}

fn end_of(event: &Model, lang: Lang) -> String {
    let values = [
        ("name", event.name.as_str()),
        ("participants", &event.participants.to_string()),
        ("bonus", &event.bonus_rp_granted.to_string()),
    ];
    said_with(lang, "ranked_event_ended", &values)
}

/// Sends what `text_of` says; gives the identifier of the message once there.
async fn tell(
    db: &ADb,
    guild_id: &str,
    event: &Model,
    text_of: fn(&Model, Lang) -> String,
) -> Option<String> {
    let channel_id = event.announce_channel_id.as_deref()?;
    match channels::to_write_in(guild_id, channel_id).await {
        Ok(found) => found?,
        Err(error) => {
            tracing::warn!(%error, guild_id, channel_id, "salon de l'événement illisible");
            return None;
        }
    };
    let text = text_of(event, language::spoken_on(db, guild_id).await);
    messages::post(channel_id, &Message::text(text))
        .await
        .inspect_err(|error| {
            tracing::warn!(%error, guild_id, channel_id, "événement de prestige non annoncé");
        })
        .ok()
}
