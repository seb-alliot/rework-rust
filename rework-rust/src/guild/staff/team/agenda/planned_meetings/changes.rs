//! `…/meetings/{meeting_id}`: a meeting changed or removed, with its event on Discord and
//! its announcement.
// Bot: staffLeadershipService.ts, `updateMeeting` and `deleteMeeting`.
use runique::{
    prelude::{serde_json::json, *},
    translation::Lang,
};

use super::{
    LONGEST_DESCRIPTION, LONGEST_NAME, USUAL_LENGTH, announcement::show_again,
    answers::MeetingInPath, channels_of, enter, not_found, own_meeting, tell_plannings,
    timezone_in,
};
use crate::record_write;
use base_discord::{
    requests::messages::remove as remove_message,
    server_content::{
        channels::to_write_in,
        scheduled_events::{self, EventSettings, Status},
    },
};
use base_web::{
    request::JsonBody,
    response::{Failure, done},
};
use base_writing::sent_values::{cut_text, date_in, text};
use entities_settings::notification;
use entities_team::{staff_meeting as meeting, staff_meeting::MeetingStatus};
use guild_core::{access::Own, staff_rows::Meeting};

/// `PATCH`: `{ title?, description?, scheduledAt?, endedAt?, status?, timezone? }`. Who
/// moderates the section changes the status alone.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MeetingInPath { meeting_id }): Path<MeetingInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let is_status_alone = sent
        .as_object()
        .is_some_and(|sent| sent.len() == 1 && sent.contains_key("status"));
    if is_status_alone {
        enter(db, &member, |rights| {
            rights.can_configure || rights.can_moderate
        })
        .await?;
    } else {
        enter(db, &member, |rights| rights.can_configure).await?;
    }
    let wrong = |key: &str| Failure::wrong(key);
    let mut changes: meeting::ActiveModel = Default::default();
    let named = |key: &str| Some(text(sent.get(key))).filter(|said| !said.is_empty());
    if let Some(title) = named("title") {
        changes.title = Set(title.to_string());
    }
    if let Some(said) = sent.get("description") {
        changes.description = Set(said.as_str().map(str::to_string));
    }
    if let Some(start) = named("scheduledAt") {
        let start = date_in(start).ok_or_else(|| wrong("api.meeting_date_invalid"))?;
        changes.scheduled_at = Set(start);
    }
    if let Some(end) = named("endedAt") {
        let end = date_in(end).ok_or_else(|| wrong("api.meeting_end_invalid"))?;
        changes.ended_at = Set(Some(end));
    }
    if let Some(status) = named("status") {
        let status = status.parse::<MeetingStatus>();
        changes.status = Set(status.map_err(|_| wrong("api.meeting_status_invalid"))?);
    }
    if sent.get("timezone").is_some() {
        changes.timezone = Set(timezone_in(&sent)?);
    }
    let changed = write(db, &member.guild_id, &meeting_id, changes)
        .await?
        .ok_or_else(not_found)?;
    let status = changed.status.db_value();
    let details = format!("Réunion {meeting_id} mise à jour. Statut: {status}");
    record_write(&engine, &member, "Mise à jour réunion", &details).await;
    Ok(Json(json!({ "meeting": Meeting::from(&changed) })).into_response())
}

/// Changes a meeting of the server, with its event and its announcement; `None` when
/// there isn't such a one.
pub async fn write(
    db: &ADb,
    guild_id: &str,
    meeting_id: &str,
    mut changes: meeting::ActiveModel,
) -> Result<Option<meeting::Model>, DbErr> {
    if own_meeting(db, guild_id, meeting_id).await?.is_none() {
        return Ok(None);
    }
    changes.id = Set(meeting_id.to_string());
    let is_moved = changes.scheduled_at.is_set() || changes.ended_at.is_set();
    // Emptied, the description leaves Discord too.
    let is_retold = changes.title.is_set() || changes.description.is_set();
    let status = changes.status.is_set();
    let changed = changes.update(db).await?;
    let status = status.then_some(&changed.status);
    if is_moved || is_retold || status.is_some() {
        follow_on_discord(guild_id, &changed, (is_moved, is_retold), status).await;
    }
    if is_moved || is_retold {
        show_again(db, guild_id, &changed).await;
    }
    tell_plannings(guild_id);
    Ok(Some(changed))
}

/// Brings the event of Discord to what changed; its refusal is only logged. An event
/// already started takes no new hours: they are sent when they changed alone.
async fn follow_on_discord(
    guild_id: &str,
    changed: &meeting::Model,
    (is_moved, is_retold): (bool, bool),
    status: Option<&MeetingStatus>,
) {
    let Some(event_id) = &changed.discord_event_id else {
        return;
    };
    let description = changed.description.as_deref().unwrap_or_default().trim();
    let start = changed.scheduled_at;
    let end = changed.ended_at.unwrap_or(start + USUAL_LENGTH);
    let event = EventSettings {
        name: is_retold.then(|| cut_text(changed.title.trim(), LONGEST_NAME)),
        description: is_retold.then(|| cut_text(description, LONGEST_DESCRIPTION)),
        starts_at: is_moved.then_some(start),
        ends_at: is_moved.then_some(end),
        status: status.and_then(|status| match status {
            MeetingStatus::Scheduled => None,
            MeetingStatus::InProgress => Some(Status::Active),
            MeetingStatus::Completed => Some(Status::Completed),
            MeetingStatus::Canceled => Some(Status::Canceled),
        }),
        ..Default::default()
    };
    if let Err(error) = scheduled_events::edit(guild_id, event_id, event, "").await {
        tracing::warn!(%error, event_id, "événement Discord d'une réunion non modifié");
    }
}

/// What goes with a meeting removed.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Along {
    pub delete_event: String,
    pub delete_message: String,
    pub delete_notifications: String,
}

/// What goes with a meeting erased.
#[derive(Clone, Copy)]
pub struct GoesToo {
    pub event: bool,
    pub message: bool,
    pub notifications: bool,
}

/// `DELETE ?deleteEvent=&deleteMessage=&deleteNotifications=`: each `true` to go too.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MeetingInPath { meeting_id }): Path<MeetingInPath>,
    Query(along): Query<Along>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, |rights| rights.can_delete).await?;
    let guild_id = member.guild_id.as_str();
    let [event, message, notifications] = [
        &along.delete_event,
        &along.delete_message,
        &along.delete_notifications,
    ]
    .map(|asked| asked == "true");
    let along = GoesToo {
        event,
        message,
        notifications,
    };
    erase(db, guild_id, &meeting_id, along).await?;
    let details = format!(
        "Réunion {meeting_id} supprimée (Event: {event}, Msg: {message}, Notif: {notifications})."
    );
    record_write(&engine, &member, "Suppression réunion", &details).await;
    Ok(done())
}

/// Erases a meeting of the server. One already gone is no failure.
pub async fn erase(
    db: &ADb,
    guild_id: &str,
    meeting_id: &str,
    along: GoesToo,
) -> Result<(), DbErr> {
    let GoesToo {
        event,
        message,
        notifications,
    } = along;
    if let Some(gone) = own_meeting(db, guild_id, meeting_id).await? {
        meeting::Entity::delete_by_id(gone.id.as_str())
            .exec(db)
            .await?;
        if let Some(event_id) = gone.discord_event_id.as_deref().filter(|_| event)
            && let Err(error) = scheduled_events::remove(guild_id, event_id).await
        {
            tracing::warn!(%error, event_id, "événement d'une réunion non retiré");
        }
        if message && let Err(failure) = remove_announcement(db, guild_id, &gone).await {
            let why = failure.said().unwrap_or_default();
            tracing::warn!(why, "annonce d'une réunion non retirée");
        }
        if notifications && let Err(error) = forget_notifications(db, guild_id, &gone.title).await {
            tracing::warn!(%error, "notifications d'une réunion non retirées");
        }
    }
    tell_plannings(guild_id);
    Ok(())
}

async fn remove_announcement(
    db: &ADb,
    guild_id: &str,
    gone: &meeting::Model,
) -> Result<(), Failure> {
    let (Some(message_id), (Some(channel_id), _)) =
        (&gone.discord_message_id, channels_of(db, guild_id).await?)
    else {
        return Ok(());
    };
    if to_write_in(guild_id, &channel_id).await?.is_some() {
        remove_message(&channel_id, message_id, "").await?;
    }
    Ok(())
}

/// The notifications that announced the meeting, known by its title only.
async fn forget_notifications(db: &ADb, guild_id: &str, title: &str) -> Result<(), DbErr> {
    let titles = ["fr", "en"].map(|lang| {
        Lang::from(lang)
            .get("bot.y6_staff_meeting_notif_title")
            .into_owned()
    });
    let named = format!("\"{title}\"");
    let told = search!(notification::Entity =>
        GuildId eq guild_id, Title in (titles), Link eq "/planning", Message contains named)
    .into_select()
    .select_only()
    .column(notification::Column::Id)
    .into_tuple::<String>()
    .all(db)
    .await?;
    if !told.is_empty() {
        notification::Entity::delete_many()
            .filter(notification::Column::Id.is_in(told))
            .exec(db)
            .await?;
    }
    Ok(())
}
