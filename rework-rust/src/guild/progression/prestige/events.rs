//! `/ranked/events`: the windows of time during which prestige points count
//! more, such as a rush of messages.
use runique::{
    chrono::TimeDelta,
    prelude::{
        Serialize,
        serde_json::{Map, Value},
        *,
    },
    translation::t,
};

use super::{Doing, enter, event_announcements};
use base_database::db::now;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{
    request::JsonBody,
    response::{Failure, done},
};
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, date, is_truthy, number},
};
use entities_progression::ranked_event::{ActiveModel, Column, Entity, Model, RankedEventStatus};
use guild_core::{access::Own, network::data_server_of};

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

/// The latest to start first.
pub(super) async fn latest(db: &ADb, data_id: &str, most: u64) -> Result<Vec<Model>, DbErr> {
    search!(Entity => GuildId eq data_id, desc StartsAt)
        .limit(most)
        .all(db)
        .await
}

#[derive(Serialize)]
pub struct EventsAnswer<'a> {
    pub events: Vec<ShownEvent<'a>>,
}

/// `GET /ranked/events`: the latest to start first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;

    let events = latest(db, &data_id, MOST_LISTED).await?;
    let events: Vec<_> = events.iter().map(event_as_json).collect();
    Ok(Json(EventsAnswer { events }).into_response())
}

#[derive(Serialize)]
pub struct EventAnswer<'a> {
    pub event: ShownEvent<'a>,
}

/// `POST /ranked/events`: `{ type, name?, multiplier?, startsAt?,
/// durationMinutes?, announceChannelId? }`. Without a start, it starts now.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let nothing = Map::new();
    let sent = body.as_object().unwrap_or(&nothing);

    let kind = sent.get("type").and_then(Value::as_str);
    let Some(kind) = kind.filter(|kind| KINDS.contains(kind)) else {
        let why = t("api.ranked_event_type_invalid");
        return Err(Failure::wrong_saying(&why));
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
        return Err(Failure::wrong_saying(&why));
    };
    let text = |name: &str| sent.get(name).and_then(Value::as_str);
    let event = NewEvent {
        kind,
        name: text("name").unwrap_or(kind),
        multiplier: number_or(sent.get("multiplier"), USUAL_MULTIPLIER),
        starts_at,
        ends_at,
        announce_channel_id: text("announceChannelId"),
        created_by: None,
    };
    let event = plan(&engine, &member.guild_id, event).await?;
    Ok((
        StatusCode::CREATED,
        Json(EventAnswer {
            event: event_as_json(&event),
        }),
    )
        .into_response())
}

/// An event to come, or that starts now.
pub struct NewEvent<'a> {
    /// `MESSAGE_RUSH`, `REACTION_STORM`, `VOCAL_TIME` or `CUSTOM`.
    pub kind: &'a str,
    pub name: &'a str,
    pub multiplier: f64,
    pub starts_at: NaiveDateTime,
    pub ends_at: NaiveDateTime,
    pub announce_channel_id: Option<&'a str>,
    pub created_by: Option<&'a str>,
}

/// Writes the event down. One that starts now is told of at once, in the background.
pub async fn plan(engine: &AEngine, guild_id: &str, new: NewEvent<'_>) -> Result<Model, DbErr> {
    let db = &engine.db;
    let name = cut_text(new.name.trim(), LONGEST_NAME);
    let status = if new.starts_at <= now() {
        RankedEventStatus::Running
    } else {
        RankedEventStatus::Scheduled
    };
    let event = ActiveModel {
        guild_id: Set(data_server_of(db, guild_id, Entity).await),
        kind: Set(new.kind.to_string()),
        name: Set(if name.is_empty() { new.kind } else { name }.to_string()),
        multiplier: Set(new.multiplier.clamp(1.0, HIGHEST_MULTIPLIER)),
        starts_at: Set(new.starts_at),
        ends_at: Set(new.ends_at),
        status: Set(status),
        announce_channel_id: Set(new.announce_channel_id.map(str::to_string)),
        created_by: Set(new.created_by.map(str::to_string)),
        ..Default::default()
    }
    .insert(db)
    .await?;

    // The bot reads the event running at every message, from its cache.
    forget_server_at_once(engine, guild_id).await;
    if event.status == RankedEventStatus::Running {
        let (engine, guild_id, event) = (engine.clone(), guild_id.to_string(), event.clone());
        tokio::spawn(async move {
            event_announcements::tell_start(&engine.db, &guild_id, &event).await;
        });
    }
    Ok(event)
}

/// `DELETE /ranked/events/{event_id}`: cancels an event that hasn't ended.
pub async fn cancel(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(EventInPath { event_id }): Path<EventInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Removing).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;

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
    Ok(done())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEvent<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    #[serde(rename = "type")]
    pub kind: &'a str,
    pub name: &'a str,
    pub multiplier: f64,
    pub starts_at: String,
    pub ends_at: String,
    pub status: &'a str,
    pub announce_channel_id: Option<&'a str>,
    pub announce_message_id: Option<&'a str>,
    pub created_by: Option<&'a str>,
    pub bonus_rp_granted: i32,
    pub participants: i32,
    pub created_at: String,
    pub updated_at: String,
}

pub(super) fn event_as_json(event: &Model) -> ShownEvent<'_> {
    ShownEvent {
        id: &event.id,
        guild_id: &event.guild_id,
        kind: &event.kind,
        name: &event.name,
        multiplier: event.multiplier,
        starts_at: iso_date(&event.starts_at),
        ends_at: iso_date(&event.ends_at),
        status: event.status.db_value(),
        announce_channel_id: event.announce_channel_id.as_deref(),
        announce_message_id: event.announce_message_id.as_deref(),
        created_by: event.created_by.as_deref(),
        bonus_rp_granted: event.bonus_rp_granted,
        participants: event.participants,
        created_at: iso_date(&event.created_at),
        updated_at: iso_date(&event.updated_at),
    }
}
