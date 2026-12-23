//! `/api/dashboard/guilds/{guild_id}/reminders`: what a member asks to be
//! reminded of, alone or about a task, a call or a meeting of the planning.
//! The bot sends each one when its time comes, in the channel chosen or in a
//! private message.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{access::InGuild, network::data_server};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::now,
        format::{is_discord_id, iso_date},
        request::JsonBody,
        response::Failure,
        sent_values::date,
    },
    discord::server,
    entities::{
        staff_call as call, staff_meeting as meeting, staff_reminder as reminder,
        staff_task as task,
    },
    routes::bot_rust::live_updates,
};

/// `GET /reminders`: the member's own, not yet sent, the soonest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let reminders = reminder::Entity::find()
        .filter(reminder::Column::GuildId.eq(data_id))
        .filter(reminder::Column::UserId.eq(member.session.user_id.as_str()))
        .filter(reminder::Column::Fired.eq(false))
        .order_by_asc(reminder::Column::TargetTime)
        .all(db)
        .await?;
    let reminders: Vec<Value> = reminders.iter().map(shown).collect();
    Ok(Json(json!({ "reminders": reminders })).into_response())
}

/// `POST /reminders`
pub async fn create(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let message = body.get("message").and_then(Value::as_str);
    let time = body.get("targetTime").filter(|time| !time.is_null());
    let (Some(message), Some(time)) = (message.filter(|message| !message.is_empty()), time) else {
        return Err(refused("api.reminder_incomplete"));
    };
    let Some(time) = date(time).filter(|time| *time > now()) else {
        return Err(refused("api.reminder_time_invalid"));
    };

    // The channel and what the reminder is about must be this server's: it
    // would otherwise post elsewhere, or copy there the title of a private
    // meeting of another server.
    let channel_id = sent_id(&body, "channelId").map_err(|()| unknown_channel())?;
    if let Some(channel_id) = channel_id
        && !is_channel_of(&member.guild_id, channel_id).await?
    {
        return Err(unknown_channel());
    }
    let data_id = data_server(db, &member.guild_id).await;
    let about = About::read(&body).map_err(|()| unknown_in_planning())?;
    if !about.is_of(db, &data_id).await? {
        return Err(unknown_in_planning());
    }

    let created = reminder::ActiveModel {
        guild_id: Set(data_id),
        user_id: Set(member.session.user_id.clone()),
        channel_id: Set(channel_id.map(String::from)),
        message: Set(message.to_string()),
        target_time: Set(time),
        task_id: Set(about.task_id.map(String::from)),
        call_id: Set(about.call_id.map(String::from)),
        meeting_id: Set(about.meeting_id.map(String::from)),
        ..Default::default()
    }
    .insert(db)
    .await?;
    told(&engine, &member.guild_id).await;
    let answer = json!({ "reminder": shown(&created) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

#[derive(Deserialize)]
pub struct ReminderInPath {
    reminder_id: String,
}

/// `DELETE /reminders/{reminder_id}`: one's own only.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(ReminderInPath { reminder_id }): Path<ReminderInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let removed = reminder::Entity::delete_many()
        .filter(reminder::Column::Id.eq(reminder_id))
        .filter(reminder::Column::GuildId.eq(data_id))
        .filter(reminder::Column::UserId.eq(member.session.user_id.as_str()))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        let why = t("api.reminder_not_found");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    told(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// What of the planning a reminder is about.
struct About<'a> {
    task_id: Option<&'a str>,
    call_id: Option<&'a str>,
    meeting_id: Option<&'a str>,
}

impl<'a> About<'a> {
    /// `Err` when one of them isn't an identifier at all.
    fn read(body: &'a Value) -> Result<Self, ()> {
        Ok(Self {
            task_id: sent_id(body, "taskId")?,
            call_id: sent_id(body, "callId")?,
            meeting_id: sent_id(body, "meetingId")?,
        })
    }

    /// Whether all of them are of the server whose data is `data_id`.
    async fn is_of(&self, db: &ADb, data_id: &str) -> Result<bool, DbErr> {
        if let Some(task_id) = self.task_id {
            let found = task::Entity::find_by_id(task_id)
                .filter(task::Column::GuildId.eq(data_id))
                .count(db);
            if found.await? == 0 {
                return Ok(false);
            }
        }
        if let Some(call_id) = self.call_id {
            let found = call::Entity::find_by_id(call_id)
                .filter(call::Column::GuildId.eq(data_id))
                .count(db);
            if found.await? == 0 {
                return Ok(false);
            }
        }
        if let Some(meeting_id) = self.meeting_id {
            let found = meeting::Entity::find_by_id(meeting_id)
                .filter(meeting::Column::GuildId.eq(data_id))
                .count(db);
            if found.await? == 0 {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// The identifier sent in `field`; `None` for a field left out, `null` or
/// empty, `Err` for what isn't a text.
fn sent_id<'a>(body: &'a Value, field: &str) -> Result<Option<&'a str>, ()> {
    match body.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(id)) => Ok(Some(id.as_str()).filter(|id| !id.is_empty())),
        Some(_) => Err(()),
    }
}

/// Whether the channel, or the open thread, is of the server.
async fn is_channel_of(guild_id: &str, channel_id: &str) -> Result<bool, Failure> {
    if !is_discord_id(channel_id) {
        return Ok(false);
    }
    let server = server::server(guild_id).await?;
    Ok(server.as_ref().as_ref().is_some_and(|server| {
        server
            .channels
            .iter()
            .any(|channel| channel.id == channel_id)
    }))
}

/// The bot reads the server again, and the plannings open on it too.
async fn told(engine: &AEngine, guild_id: &str) {
    forget_server_at_once(engine, guild_id).await;
    live_updates::tell_pages(guild_id, live_updates::PLANNING);
}

pub fn shown(reminder: &reminder::Model) -> Value {
    json!({
        "id": reminder.id,
        "guildId": reminder.guild_id,
        "userId": reminder.user_id,
        "channelId": reminder.channel_id,
        "message": reminder.message,
        "targetTime": iso_date(&reminder.target_time),
        "fired": reminder.fired,
        "createdAt": iso_date(&reminder.created_at),
        "updatedAt": iso_date(&reminder.updated_at),
        "taskId": reminder.task_id,
        "callId": reminder.call_id,
        "meetingId": reminder.meeting_id,
    })
}

fn unknown_channel() -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t("bot.x9_reminder_err_channel"))
}

fn unknown_in_planning() -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t("bot.x9_reminder_err_planning"))
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}
