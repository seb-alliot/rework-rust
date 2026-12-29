//! `POST /meetings`: planning a meeting of the staff. Discord shows it among its events,
//! the channel of the announcements says it, and everyone in the staff is told.
// Bot: routes/dashboard/leadership/meetings.ts and staffLeadershipService.ts, `createMeeting`.
mod announcement;
pub mod answers;
pub mod changes;
mod told_staff;

use runique::chrono::TimeDelta;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::meetings::MEETINGS;
use crate::{record_write, refused};
use announcement::{announce, show_again};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::now;
use base_discord::server_content::{
    channels::{self, Found},
    scheduled_events::{self, EventSettings, Place},
    server::kind,
};
use base_scheduling::time_zones::known;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{cut_text, date_in, text};
use entities_servers::guild;
use entities_team::{staff_meeting as meeting, staff_meeting::MeetingStatus};
use guild_core::{
    access::{InGuild, Own},
    features::{rights::Rights, sections::Sections},
    language,
    network::data_server,
    staff_rows::Meeting,
};
use told_staff::{hour_of, tell_staff};

/// Discord takes no longer ones.
const LONGEST_NAME: usize = 100;
const LONGEST_DESCRIPTION: usize = 1000;
/// How long a meeting without an end lasts.
const USUAL_LENGTH: TimeDelta = TimeDelta::hours(1);

/// Refuses who has none of the rights `needed` on the meetings.
async fn enter(db: &ADb, member: &InGuild, needed: fn(Rights) -> bool) -> Result<(), Failure> {
    let rights = Sections::of(db, member, MEETINGS).await?.rights(MEETINGS);
    if member.access.can_manage_settings() || needed(rights) {
        Ok(())
    } else {
        Err(refused(StatusCode::FORBIDDEN, "api.meeting_write_refused"))
    }
}

/// The plannings open on the server, and their meetings.
fn tell_plannings(guild_id: &str) {
    tell_pages(guild_id, live_updates::PLANNING);
    tell_pages(guild_id, live_updates::MEETINGS);
}

/// A meeting to plan.
pub(super) struct NewMeeting<'a> {
    pub author_id: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub starts_at: NaiveDateTime,
    pub ends_at: Option<NaiveDateTime>,
    /// The time zone it was written in; the one of the server without any.
    pub timezone: Option<String>,
}

/// `{ title, description?, scheduledAt, endedAt?, timezone? }`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, |rights| rights.can_configure).await?;
    let wrong = |key: &str| refused(StatusCode::BAD_REQUEST, key);
    let (title, start) = (text(sent.get("title")), text(sent.get("scheduledAt")));
    if title.is_empty() || start.is_empty() {
        return Err(wrong("api.meeting_incomplete"));
    }
    let starts_at = date_in(start).ok_or_else(|| wrong("api.meeting_date_invalid"))?;
    let ends_at = match text(sent.get("endedAt")) {
        "" => None,
        end => Some(date_in(end).ok_or_else(|| wrong("api.meeting_end_invalid"))?),
    };
    let new = NewMeeting {
        author_id: &member.session.user_id,
        title,
        description: text(sent.get("description")),
        starts_at,
        ends_at,
        timezone: timezone_in(&sent)?,
    };
    let planned = plan(&engine, &member.guild_id, new).await?;

    let when = hour_of(db, &member.guild_id, &planned, "fr").await?;
    let details = format!("Réunion \"{title}\" planifiée pour le {when}");
    record_write(&engine, &member, "Création réunion", &details).await;
    tell_plannings(&member.guild_id);
    let answer = json!({ "meeting": Meeting::from(&planned) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// The time zone sent, `None` for the one of the server.
fn timezone_in(sent: &Value) -> Result<Option<String>, Failure> {
    let Some(zone) = sent.get("timezone").filter(|zone| !zone.is_null()) else {
        return Ok(None);
    };
    let zone = known(zone);
    let why = "api.meeting_timezone_invalid";
    Ok(Some(
        zone.ok_or_else(|| refused(StatusCode::BAD_REQUEST, why))?,
    ))
}

/// Plans a meeting, whoever asks: a poll that closes does too. Nothing stays of one that
/// couldn't be announced.
pub(super) async fn plan(
    engine: &AEngine,
    guild_id: &str,
    new: NewMeeting<'_>,
) -> Result<meeting::Model, Failure> {
    let db = &engine.db;
    let lang = language::spoken_on(db, guild_id).await;
    let because =
        |key: &str| Failure::refused(StatusCode::BAD_REQUEST, &lang.get(&format!("bot.{key}")));
    // Discord refuses an event already past, and an end before the start.
    if new.starts_at <= now() {
        return Err(because("y6_staff_meeting_past"));
    }
    if new.ends_at.is_some_and(|end| end <= new.starts_at) {
        return Err(because("y6_staff_meeting_end_before"));
    }
    let (announced_in, held_in) = channels_of(db, guild_id).await?;
    let (Some(announced_in), Some(held_in)) = (announced_in, held_in) else {
        return Err(because("y6_staff_meeting_no_channels"));
    };
    let announced_in = own_channel(guild_id, &announced_in, [kind::TEXT, kind::ANNOUNCEMENT])
        .await?
        .ok_or_else(|| because("y6_staff_meeting_bad_announce"))?;
    let held_in = own_channel(guild_id, &held_in, [kind::VOICE, kind::STAGE])
        .await?
        .ok_or_else(|| because("y6_staff_meeting_bad_voice"))?;

    let ends_at = new.ends_at.unwrap_or(new.starts_at + USUAL_LENGTH);
    let usual = lang.get("bot.y6_staff_meeting_default_desc");
    let said = Some(new.description.trim()).filter(|said| !said.is_empty());
    let event = EventSettings {
        name: Some(cut_text(new.title.trim(), LONGEST_NAME)),
        description: Some(cut_text(said.unwrap_or(&usual), LONGEST_DESCRIPTION)),
        starts_at: Some(new.starts_at),
        ends_at: Some(ends_at),
        place: Some(if held_in.kind == kind::STAGE {
            Place::Stage(&held_in.id)
        } else {
            Place::Voice(&held_in.id)
        }),
        ..Default::default()
    };
    let reason = lang
        .get("bot.y6_staff_meeting_create_reason")
        .replace("{user}", new.author_id);
    let event_id = scheduled_events::create(guild_id, event, &reason).await?;

    let row = meeting::ActiveModel {
        guild_id: Set(data_server(db, guild_id).await),
        created_by_user_id: Set(new.author_id.to_string()),
        title: Set(new.title.to_string()),
        description: Set(Some(new.description.to_string())),
        scheduled_at: Set(new.starts_at),
        ended_at: Set(Some(ends_at)),
        discord_event_id: Set(Some(event_id.clone())),
        voice_channel_id: Set(Some(held_in.id)),
        timezone: Set(new.timezone),
        status: Set(MeetingStatus::Scheduled),
        ..Default::default()
    };
    let written = async {
        let planned = row.insert(db).await?;
        match announce(db, &announced_in.id, &planned, lang).await {
            Ok(announced) => Ok(announced),
            Err(failure) => {
                meeting::Entity::delete_by_id(planned.id).exec(db).await?;
                Err(failure)
            }
        }
    };
    let planned = match written.await {
        Ok(planned) => planned,
        Err(failure) => {
            if let Err(error) = scheduled_events::remove(guild_id, &event_id).await {
                tracing::warn!(%error, event_id, "événement d'une réunion abandonnée non retiré");
            }
            return Err(failure);
        }
    };

    if let Err(error) = answers::excuse_absent(db, &planned).await {
        tracing::warn!(%error, meeting_id = planned.id, "absences non reportées sur une réunion");
    }
    if let Err(error) = tell_staff(db, guild_id, &planned, lang).await {
        tracing::warn!(%error, meeting_id = planned.id, "réunion non annoncée au staff");
    }
    // Shows those already known to be away.
    show_again(db, guild_id, &planned).await;
    Ok(planned)
}

/// Where the meetings are announced, and where they are held.
async fn channels_of(db: &ADb, guild_id: &str) -> Result<(Option<String>, Option<String>), DbErr> {
    let chosen = search!(guild::Entity => Id eq guild_id)
        .into_select()
        .select_only()
        .columns([
            guild::Column::MeetingAnnouncementChannelId,
            guild::Column::MeetingVoiceChannelId,
        ])
        .into_tuple::<(Option<String>, Option<String>)>()
        .one(db)
        .await?
        .unwrap_or_default();
    let set = |id: Option<String>| id.filter(|id| !id.is_empty());
    Ok((set(chosen.0), set(chosen.1)))
}

/// The channel when it is of the server and of one of the `kinds`.
async fn own_channel(
    guild_id: &str,
    channel_id: &str,
    kinds: [u8; 2],
) -> Result<Option<Found>, Failure> {
    let found = channels::read(channel_id).await?;
    Ok(found.filter(|channel| {
        channel.guild_id.as_deref() == Some(guild_id) && kinds.contains(&channel.kind)
    }))
}

/// The meeting, when it is one of the server's.
async fn own_meeting(
    db: &ADb,
    guild_id: &str,
    meeting_id: &str,
) -> Result<Option<meeting::Model>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    search!(meeting::Entity => Id eq meeting_id, GuildId eq data_id)
        .first(db)
        .await
}

fn not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.meeting_not_found")
}
