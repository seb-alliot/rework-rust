//! What the assistants of the MCP server ask by name: planning a meeting, changing one, or
//! erasing it.
// Bot: write-staff-leadership.ts.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use base_web::response::Failure;
use base_writing::sent_values::date_in;
use discord_shared::{checks::failures::Failed, module::Request};
use entities_team::staff_meeting::ActiveModel;
use guild_core::staff_rows::Meeting;
use guild_staff::agenda::planned_meetings::{
    NewMeeting,
    changes::{GoesToo, erase, write},
    plan,
};

const UNREADABLE: Failed = Failed::Undelivered("demande de réunion illisible");

#[derive(Deserialize)]
struct ToPlan {
    author: String,
    title: String,
    #[serde(default)]
    description: String,
    start: String,
    end: Option<String>,
}

#[derive(Deserialize)]
struct ToChange {
    meeting: String,
    title: Option<String>,
    description: Option<String>,
    start: Option<String>,
    end: Option<String>,
    status: Option<String>,
}

#[derive(Deserialize)]
struct ToErase {
    meeting: String,
    event: bool,
    message: bool,
    notifications: bool,
}

/// The date `written`, `None` without any.
fn date(written: Option<&str>) -> Result<Option<NaiveDateTime>, Failed> {
    let date = written.map(|written| date_in(written).ok_or(UNREADABLE));
    date.transpose()
}

/// Answers with the meeting, or with `refused`: why it can't be.
pub async fn plan_one(request: &Request) -> Result<Value, Failed> {
    let asked = ToPlan::deserialize(&request.body).map_err(|_| UNREADABLE)?;
    let new = NewMeeting {
        author_id: &asked.author,
        title: &asked.title,
        description: &asked.description,
        starts_at: date_in(&asked.start).ok_or(UNREADABLE)?,
        ends_at: date(asked.end.as_deref())?,
        timezone: None,
    };
    match plan(&request.engine, &request.guild_id, new).await {
        Ok(planned) => Ok(json!({ "meeting": Meeting::from(&planned) })),
        Err(refusal @ Failure::Refused(..)) => Ok(json!({ "refused": refusal.said() })),
        Err(failure) => Err(failure.into()),
    }
}

/// Answers with the meeting, or with nothing when there isn't such a one.
pub async fn change(request: &Request) -> Result<Value, Failed> {
    let asked = ToChange::deserialize(&request.body).map_err(|_| UNREADABLE)?;
    let mut changes: ActiveModel = Default::default();
    if let Some(title) = asked.title {
        changes.title = Set(title);
    }
    if let Some(description) = asked.description {
        changes.description = Set(Some(description));
    }
    if let Some(start) = date(asked.start.as_deref())? {
        changes.scheduled_at = Set(start);
    }
    if let Some(end) = date(asked.end.as_deref())? {
        changes.ended_at = Set(Some(end));
    }
    if let Some(status) = &asked.status {
        changes.status = Set(status.parse().map_err(|_| UNREADABLE)?);
    }
    let (db, guild_id) = (&request.engine.db, request.guild_id.as_str());
    let changed = write(db, guild_id, &asked.meeting, changes).await?;
    Ok(json!(changed.as_ref().map(Meeting::from)))
}

pub async fn remove(request: &Request) -> Result<Value, Failed> {
    let asked = ToErase::deserialize(&request.body).map_err(|_| UNREADABLE)?;
    let along = GoesToo {
        event: asked.event,
        message: asked.message,
        notifications: asked.notifications,
    };
    let (db, guild_id) = (&request.engine.db, request.guild_id.as_str());
    erase(db, guild_id, &asked.meeting, along).await?;
    Ok(Value::Null)
}
