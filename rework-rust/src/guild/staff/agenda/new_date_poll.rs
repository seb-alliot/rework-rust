//! `POST /date-polls`: asking the staff when a meeting or a call suits them.
//! `…/{poll_id}/close`: planning it at the time chosen.
// Bot: datePollService.ts, `createPoll` and `closePoll`.
use std::ops::RangeInclusive;

use runique::chrono::TimeDelta;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{
    clock_of_server,
    date_polls::{DatePollInPath, OPEN, row_of},
    planned_calls::{self, NewCall},
    planned_meetings::{self, NewMeeting},
    staff_only,
};
use crate::refused;
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::now;
use base_scheduling::written_dates;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::IsoDate,
    sent_values::{clamped, cut_text, date, is_truthy, text},
};
use entities_team::{date_poll as poll, date_poll_vote as vote, staff_member};
use guild_core::{access::Own, language, network::data_server_of};
use member_notifications::{
    kinds::{DATE_POLL, Severity},
    sending::{Notice, Ways, send_to_each},
};

const MEETING: &str = "MEETING";
const CALL: &str = "CALL";
const CLOSED: &str = "CLOSED";
/// How many times are proposed.
const SLOTS: RangeInclusive<usize> = 2..=20;
/// In minutes.
const LENGTHS: RangeInclusive<i32> = 15..=480;
const USUAL_LENGTH: i32 = 60;
const LONGEST_TITLE: usize = 100;
const LONGEST_DESCRIPTION: usize = 500;

fn wrong(key: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, key)
}

/// `{ title, description?, kind, durationMin?, slots, inviteeIds? }`, by anyone in the
/// staff.
pub async fn open(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = staff_only(db, &member).await?;
    let title = text(sent.get("title")).trim();
    if title.is_empty() {
        return Err(wrong("api.date_poll_title_missing"));
    }
    let kind = text(sent.get("kind"));
    if ![MEETING, CALL].contains(&kind) {
        return Err(wrong("api.date_poll_kind_invalid"));
    }
    let slots = sent.get("slots").and_then(Value::as_array);
    let mut slots: Vec<NaiveDateTime> = slots.into_iter().flatten().filter_map(date).collect();
    slots.sort_unstable();
    slots.dedup();
    if !SLOTS.contains(&slots.len()) {
        return Err(wrong("api.date_poll_slots_count"));
    }
    if slots.first().is_some_and(|first| *first <= now()) {
        return Err(wrong("api.date_poll_slots_past"));
    }

    let creator_id = member.session.user_id.as_str();
    let named = sent.get("inviteeIds").and_then(Value::as_array);
    let named: Vec<&str> = named
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let staff_data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
    let invited = invited_among(db, &staff_data_id, named, creator_id).await?;
    let length = sent.get("durationMin").filter(|sent| is_truthy(sent));
    let description = cut_text(text(sent.get("description")).trim(), LONGEST_DESCRIPTION);
    let opened = poll::ActiveModel {
        guild_id: Set(data_id),
        title: Set(cut_text(title, LONGEST_TITLE).to_string()),
        description: Set((!description.is_empty()).then(|| description.to_string())),
        kind: Set(kind.to_string()),
        duration_min: Set(clamped(length, LENGTHS, USUAL_LENGTH)),
        slots: Set(Some(slots)),
        creator_id: Set(creator_id.to_string()),
        invitee_ids: Set(Some(invited)),
        ..Default::default()
    }
    .insert(db)
    .await?;

    let lang = language::chosen(db, &member.guild_id).await;
    let heading = lang.get("bot.ntf_date_poll_title");
    let message = lang.get("bot.ntf_date_poll_body");
    let message = message.replace("{title}", &opened.title);
    let notice = Notice {
        guild_id: &member.guild_id,
        user_id: "",
        kind: &DATE_POLL,
        title: &heading,
        message: &message,
        severity: Severity::Info,
        link: Some("/planning"),
        actor_id: None,
        data: None,
    };
    let invited = opened.invitee_ids.iter().flatten().map(String::as_str);
    send_to_each(db, invited, &notice, Ways::default).await;
    tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok((StatusCode::CREATED, Json(json!({ "poll": row_of(opened) }))).into_response())
}

/// Those of the staff among the accounts `named`, without who asks.
async fn invited_among(
    db: &ADb,
    data_id: &str,
    named: Vec<&str>,
    creator_id: &str,
) -> Result<Vec<String>, DbErr> {
    if named.is_empty() {
        return Ok(Vec::new());
    }
    search!(staff_member::Entity => GuildId eq data_id, UserId in (named), UserId ne creator_id)
        .into_select()
        .select_only()
        .column(staff_member::Column::UserId)
        .distinct()
        .into_tuple()
        .all(db)
        .await
}

/// `{ slot }`: by who asked, or an administrator. Those the time suits are invited to a
/// call.
pub async fn close(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(DatePollInPath { poll_id }): Path<DatePollInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = staff_only(db, &member).await?;
    let asked = search!(poll::Entity => Id eq poll_id.as_str(), GuildId eq data_id)
        .first(db)
        .await?
        .ok_or_else(|| wrong("api.date_poll_not_found"))?;
    if asked.creator_id != member.session.user_id && !member.access.can_manage_settings() {
        return Err(wrong("api.date_poll_not_yours"));
    }
    let slot = sent
        .get("slot")
        .and_then(date)
        .filter(|slot| asked.slots.iter().flatten().any(|known| known == slot))
        .ok_or_else(|| wrong("api.date_poll_slot_invalid"))?;

    // Taken at once: two clicks don't plan two meetings.
    if !move_to(db, &poll_id, (OPEN, CLOSED), Some(slot)).await? {
        return Err(wrong("api.date_poll_already_closed"));
    }
    if let Err(failure) = plan_at(&engine, guild_id, &asked, slot).await {
        // Nothing was planned: another time can be tried.
        move_to(db, &poll_id, (CLOSED, OPEN), None).await?;
        return Err(failure);
    }
    tell_pages(guild_id, live_updates::PLANNING);
    if asked.kind == MEETING {
        tell_pages(guild_id, live_updates::MEETINGS);
    }
    let zone = clock_of_server(db, guild_id).await?;
    let label = written_dates::short(slot, zone, "fr");
    Ok(Json(json!({ "slot": IsoDate(slot), "label": label })).into_response())
}

/// Whether the poll went from one status to the other: `false` when it had moved already.
async fn move_to(
    db: &ADb,
    poll_id: &str,
    (from, to): (&str, &str),
    chosen: Option<NaiveDateTime>,
) -> Result<bool, DbErr> {
    let moved = poll::Entity::update_many()
        .set(poll::ActiveModel {
            status: Set(to.to_string()),
            chosen_slot: Set(chosen),
            ..Default::default()
        })
        .filter(poll::Column::Id.eq(poll_id))
        .filter(poll::Column::Status.eq(from))
        .exec(db)
        .await?;
    Ok(moved.rows_affected > 0)
}

async fn plan_at(
    engine: &AEngine,
    guild_id: &str,
    asked: &poll::Model,
    slot: NaiveDateTime,
) -> Result<(), Failure> {
    let description = asked.description.as_deref();
    if asked.kind == MEETING {
        let new = NewMeeting {
            author_id: &asked.creator_id,
            title: &asked.title,
            description: description.unwrap_or_default(),
            starts_at: slot,
            ends_at: Some(slot + TimeDelta::minutes(asked.duration_min.into())),
            timezone: None,
        };
        return planned_meetings::plan(engine, guild_id, new)
            .await
            .map(|_| ());
    }
    let votes = search!(vote::Entity => PollId eq asked.id.as_str())
        .all(&engine.db)
        .await?;
    let suits = |vote: &&vote::Model| {
        let mut given = vote.yes.iter().chain(&vote.maybe).flatten();
        given.any(|given| *given == slot) && vote.user_id != asked.creator_id
    };
    let new = NewCall {
        author_id: &asked.creator_id,
        title: &asked.title,
        description,
        starts_at: slot,
        channel_mode: "EXISTING",
        channel_type: None,
        channel_id: None,
        is_temporary: false,
        invited: votes
            .iter()
            .filter(suits)
            .map(|vote| vote.user_id.as_str())
            .collect(),
    };
    planned_calls::plan(engine, guild_id, new).await.map(|_| ())
}
