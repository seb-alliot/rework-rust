//! `/ranked/events`: the windows of time during which prestige points count
//! more, such as a rush of messages.
use chrono::TimeDelta;
use runique::{prelude::*, translation::t};
use serde_json::{Map, Value, json};

use super::PRESTIGE;
use crate::{
    common::{
        bot_cache::forget_server_at_once,
        db::now,
        format::iso_date,
        request::JsonBody,
        response::Failure,
        sent_values::{cut, date, is_truthy, number},
    },
    entities::ranked_event::{ActiveModel, Column, Entity, Model, RankedEventStatus},
    guild::{access::InGuild, features::sections::Sections, network::data_server},
};

const KINDS: [&str; 4] = ["MESSAGE_RUSH", "REACTION_STORM", "VOCAL_TIME", "CUSTOM"];
const MOST_LISTED: u64 = 50;
const LONGEST_NAME: usize = 80;
const USUAL_MINUTES: f64 = 60.0;
/// From five minutes to a day.
const SHORTEST_MINUTES: f64 = 5.0;
const LONGEST_MINUTES: f64 = 1440.0;
const USUAL_MULTIPLIER: f64 = 2.0;
/// Under 1 an event would quietly take points away; the ceiling keeps the
/// points from inflating.
const HIGHEST_MULTIPLIER: f64 = 10.0;

#[derive(Deserialize)]
pub struct EventInPath {
    event_id: String,
}

/// `number` as JavaScript's `Number(value) || usual`.
fn number_or(value: Option<&Value>, usual: f64) -> f64 {
    number(value)
        .filter(|number| *number != 0.0)
        .unwrap_or(usual)
}

/// `GET /ranked/events`: the latest to start first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, PRESTIGE).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let events = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_desc(Column::StartsAt)
        .limit(MOST_LISTED)
        .all(db)
        .await?;

    let events: Vec<Value> = events.iter().map(shown).collect();
    Ok(Json(json!({ "events": events })).into_response())
}

/// `POST /ranked/events`: `{ type, name?, multiplier?, startsAt?,
/// durationMinutes?, announceChannelId? }`. Without a start, it starts now.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, PRESTIGE).await?;
    let nothing = Map::new();
    let sent = body.as_object().unwrap_or(&nothing);
    let data_id = data_server(db, &member.guild_id).await;

    let kind = sent.get("type").and_then(Value::as_str);
    let Some(kind) = kind.filter(|kind| KINDS.contains(kind)) else {
        let why = t("api.ranked_event_type_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let minutes = number_or(sent.get("durationMinutes"), USUAL_MINUTES)
        .clamp(SHORTEST_MINUTES, LONGEST_MINUTES);
    let starts_at = match sent.get("startsAt").filter(|sent| is_truthy(sent)) {
        Some(sent) => date(sent),
        None => Some(now()),
    };
    let ends_at = starts_at.and_then(|starts_at| {
        starts_at.checked_add_signed(TimeDelta::milliseconds((minutes * 60_000.0) as i64))
    });
    let (Some(starts_at), Some(ends_at)) = (starts_at, ends_at) else {
        let why = t("api.ranked_event_start_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let name = sent.get("name").and_then(Value::as_str).unwrap_or(kind);
    let name = Some(cut(name.trim(), LONGEST_NAME))
        .filter(|name| !name.is_empty())
        .unwrap_or(kind);
    let multiplier =
        number_or(sent.get("multiplier"), USUAL_MULTIPLIER).clamp(1.0, HIGHEST_MULTIPLIER);
    let status = if starts_at <= now() {
        RankedEventStatus::Running
    } else {
        RankedEventStatus::Scheduled
    };
    let channel = sent.get("announceChannelId").and_then(Value::as_str);

    let event = ActiveModel {
        guild_id: Set(data_id),
        kind: Set(kind.to_string()),
        name: Set(name.to_string()),
        multiplier: Set(multiplier),
        starts_at: Set(starts_at),
        ends_at: Set(ends_at),
        status: Set(status),
        announce_channel_id: Set(channel.map(str::to_string)),
        ..Default::default()
    }
    .insert(db)
    .await?;

    // The bot reads the event running at every message, from its cache.
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok((StatusCode::CREATED, Json(json!({ "event": shown(&event) }))).into_response())
}

/// `DELETE /ranked/events/{event_id}`: cancels an event that hasn't ended.
pub async fn cancel(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, PRESTIGE).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let cancelled = Entity::update_many()
        .set(ActiveModel {
            status: Set(RankedEventStatus::Cancelled),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(event_id))
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.is_in([RankedEventStatus::Scheduled, RankedEventStatus::Running]))
        .exec(db)
        .await?;
    if cancelled.rows_affected == 0 {
        let why = t("api.ranked_event_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }

    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

fn shown(event: &Model) -> Value {
    json!({
        "id": event.id,
        "guildId": event.guild_id,
        "type": event.kind,
        "name": event.name,
        "multiplier": event.multiplier,
        "startsAt": iso_date(&event.starts_at),
        "endsAt": iso_date(&event.ends_at),
        "status": event.status.db_value(),
        "announceChannelId": event.announce_channel_id,
        "announceMessageId": event.announce_message_id,
        "createdBy": event.created_by,
        "bonusRpGranted": event.bonus_rp_granted,
        "participants": event.participants,
        "createdAt": iso_date(&event.created_at),
        "updatedAt": iso_date(&event.updated_at),
    })
}
