//! The event planned on Discord for a custom event or a quick tournament.
use runique::chrono::TimeDelta;
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};

use base_database::db::now;
use base_scheduling::background::run_in_background;
use base_writing::sent_values::{cut_text, date_in, text};
use entities_community_life::event::{ActiveModel, Column, Entity, EventStatus, EventType, Model};
use guild_core::mirrored_events::{self, Mirrored};

const LONGEST_NAME: usize = 100;
/// Without an end chosen by the staff.
const USUAL_LENGTH: TimeDelta = TimeDelta::hours(2);

/// Whether the event is announced to who may sign up, rather than played in a channel.
pub(crate) fn is_announced(kind: &EventType) -> bool {
    matches!(kind, EventType::Custom | EventType::Tournament)
}

/// When it starts, for one that has a date.
pub(crate) fn start_of(event: &Model) -> Option<NaiveDateTime> {
    let is_planned = event.trigger_type.as_deref() == Some("SCHEDULED");
    date_in(event.trigger_value.as_deref().filter(|_| is_planned)?)
}

/// What Discord should show, `None` for nothing. `reopens`: it is being published, even
/// if it was over.
fn wanted(event: &Model, reopens: bool) -> Option<Mirrored> {
    let field = |name: &str| event.config.as_ref().and_then(|config| config.get(name));
    let starts_at = start_of(event)?;
    let is_over = matches!(
        event.status,
        EventStatus::Completed | EventStatus::Cancelled
    );
    if field("createDiscordEvent").and_then(Value::as_bool) == Some(false) || (is_over && !reopens)
    {
        return None;
    }
    let ends_at = date_in(text(field("endTime")))
        .filter(|end| *end > starts_at)
        .unwrap_or(starts_at + USUAL_LENGTH);
    let place = match text(field("location")) {
        "" => "Discord",
        place => place,
    };
    let current = now();
    Some(Mirrored {
        name: cut_text(event.title.trim(), LONGEST_NAME).to_string(),
        description: event.description.clone().unwrap_or_default(),
        place: place.to_string(),
        starts_at,
        ends_at,
        is_live: starts_at <= current && current < ends_at,
        image: None,
    })
}

/// Keeps the identifier of the planned event; `false` when the event changed meanwhile.
async fn keep(db: &ADb, event: &Model, planned_id: Option<String>) -> Result<bool, DbErr> {
    let known = match event.discord_event_id.as_deref() {
        Some(id) => Column::DiscordEventId.eq(id),
        None => Column::DiscordEventId.is_null(),
    };
    let kept = Entity::update_many()
        .set(ActiveModel {
            discord_event_id: Set(planned_id),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(&event.id))
        .filter(Column::Status.eq(event.status.clone()))
        .filter(known)
        .exec(db)
        .await?;
    Ok(kept.rows_affected > 0)
}

/// Brings the planned event to what the event is now. A draft gains one only when it is
/// `asked`: at its creation, or once published.
pub(crate) async fn follow(
    db: &ADb,
    guild_id: &str,
    event_id: &str,
    asked: bool,
) -> Result<(), DbErr> {
    let Some(event) = search!(Entity => Id eq event_id).first(db).await? else {
        return Ok(());
    };
    let is_plain_draft = event.discord_event_id.is_none() && event.status == EventStatus::Draft;
    if !is_announced(&event.kind) || (is_plain_draft && !asked) {
        return Ok(());
    }
    let wanted = wanted(&event, asked);
    let current = event.discord_event_id.as_deref();
    let event = &event;
    let save = |planned_id| keep(db, event, planned_id);
    mirrored_events::follow(guild_id, current, wanted.as_ref(), save).await;
    Ok(())
}

/// The same aside, for an event that is over.
pub(crate) fn follow_aside(engine: &AEngine, guild_id: &str, event_id: &str) {
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    let event_id = event_id.to_string();
    run_in_background("événement planifié", async move {
        follow(&engine.db, &guild_id, &event_id, false).await
    });
}
