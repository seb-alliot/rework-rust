//! `/api/dashboard/guilds/{guild_id}/reminders`: what a member asks to be
//! reminded of, alone or about a task, a call or a meeting of the planning.
//! The bot sends each one when its time comes, in the channel chosen or in a
//! private message: `/reminder` and its task (`discord_reminders`) follow the
//! same rules.
pub mod due;
pub mod formulaires;
pub mod linked;
pub mod repeat;
mod routes;
pub mod saving;
pub mod snooze;
pub mod starting_calls;

pub use routes::routes;
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use base_bot::told::live_updates;
use base_database::db::now;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::IsoDate,
    sent_values::{date, is_truthy},
};
use entities_team::staff_reminder as reminder;
use guild_core::access::InGuild;

use self::{
    repeat::Repeat,
    saving::{About, Asked, NotSaved},
};

#[derive(Serialize)]
pub struct RemindersAnswer<'a> {
    pub reminders: Vec<ShownReminder<'a>>,
}

/// `GET /reminders`: the member's own, not yet sent, the soonest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let reminders = saving::waiting(db, &member.guild_id, &member.session.user_id).await?;
    let reminders = reminders.iter().map(ShownReminder::from).collect();
    Ok(Json(RemindersAnswer { reminders }).into_response())
}

#[derive(Serialize)]
pub struct CreatedReminder<'a> {
    pub reminder: ShownReminder<'a>,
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

    let repeat = body.get("repeat").filter(|repeat| is_truthy(repeat));
    let repeat = match repeat {
        None => None,
        Some(sent) => {
            let known = sent.as_str().and_then(Repeat::named);
            Some(known.ok_or_else(|| refused("api.reminder_repeat_invalid"))?)
        }
    };

    let channel_id = sent_id(&body, "channelId").map_err(|()| unknown_channel())?;
    let about = about_in(&body).map_err(|()| unknown_in_planning())?;
    let asked = Asked {
        guild_id: &member.guild_id,
        user_id: &member.session.user_id,
        channel_id,
        message,
        target_time: time,
        repeat,
        about,
    };
    let created = saving::save(db, asked).await.map_err(|why| match why {
        NotSaved::UnknownChannel => unknown_channel(),
        NotSaved::UnknownInPlanning => unknown_in_planning(),
        NotSaved::Discord(error) => error.into(),
        NotSaved::Database(error) => error.into(),
    })?;
    told(&engine, &member.guild_id).await;
    let answer = CreatedReminder {
        reminder: (&created).into(),
    };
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
    let user_id = &member.session.user_id;
    if !saving::remove(db, &member.guild_id, user_id, &reminder_id).await? {
        let why = t("api.reminder_not_found");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    told(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// What of the planning is sent; `Err` when one of them isn't an identifier at all.
fn about_in(body: &Value) -> Result<About<'_>, ()> {
    Ok(About {
        task_id: sent_id(body, "taskId")?,
        call_id: sent_id(body, "callId")?,
        meeting_id: sent_id(body, "meetingId")?,
    })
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

/// The bot reads the server again, and the plannings open on it too.
async fn told(engine: &AEngine, guild_id: &str) {
    forget_server_at_once(engine, guild_id).await;
    live_updates::tell_pages(guild_id, live_updates::PLANNING);
}

/// A reminder as the pages read it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownReminder<'a> {
    id: &'a str,
    guild_id: &'a str,
    user_id: &'a str,
    channel_id: Option<&'a str>,
    message: &'a str,
    target_time: IsoDate,
    fired: bool,
    repeat: Option<&'a str>,
    repeat_from: Option<IsoDate>,
    created_at: IsoDate,
    updated_at: IsoDate,
    task_id: Option<&'a str>,
    call_id: Option<&'a str>,
    meeting_id: Option<&'a str>,
}

impl<'a> From<&'a reminder::Model> for ShownReminder<'a> {
    fn from(reminder: &'a reminder::Model) -> Self {
        Self {
            id: &reminder.id,
            guild_id: &reminder.guild_id,
            user_id: &reminder.user_id,
            channel_id: reminder.channel_id.as_deref(),
            message: &reminder.message,
            target_time: IsoDate(reminder.target_time),
            fired: reminder.fired,
            repeat: reminder.repeat.as_deref(),
            repeat_from: reminder.repeat_from.map(IsoDate),
            created_at: IsoDate(reminder.created_at),
            updated_at: IsoDate(reminder.updated_at),
            task_id: reminder.task_id.as_deref(),
            call_id: reminder.call_id.as_deref(),
            meeting_id: reminder.meeting_id.as_deref(),
        }
    }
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
