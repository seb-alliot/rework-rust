//! The events planned on a server, changed. `base_redis` reads them, for the
//! calendars.
use reqwest::Method;
use runique::prelude::{Deserialize, NaiveDateTime, Serialize};

use crate::{
    DiscordError,
    requests::{
        api::{as_bot, change, read as answer_of, remove as remove_at},
        checked_id,
    },
};
use base_writing::format::IsoDate;

/// Under Discord's numbers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Scheduled = 1,
    Active = 2,
    Completed = 3,
    Canceled = 4,
}

impl Status {
    fn of(number: u8) -> Option<Self> {
        [
            Self::Scheduled,
            Self::Active,
            Self::Completed,
            Self::Canceled,
        ]
        .into_iter()
        .find(|status| *status as u8 == number)
    }
}

/// Where an event happens.
#[derive(Clone, Copy)]
pub enum Place<'a> {
    /// In a voice channel, or on a stage.
    Voice(&'a str),
    Stage(&'a str),
    /// Anywhere else, in a few words.
    Elsewhere(&'a str),
}

/// What an event is set to; what isn't said stays. A new one needs its name, its
/// start and its place, and its end when it is elsewhere.
#[derive(Clone, Copy, Default)]
pub struct EventSettings<'a> {
    pub name: Option<&'a str>,
    pub description: Option<&'a str>,
    pub starts_at: Option<NaiveDateTime>,
    pub ends_at: Option<NaiveDateTime>,
    pub place: Option<Place<'a>>,
    pub status: Option<Status>,
    /// Its picture, written `data:image/png;base64,…`.
    pub image: Option<&'a str>,
}

#[derive(Serialize)]
struct Written<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    scheduled_start_time: Option<IsoDate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    scheduled_end_time: Option<IsoDate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    channel_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    entity_metadata: Option<Location<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    entity_type: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    image: Option<&'a str>,
    /// Seen by the members of the server alone: Discord knows no other.
    privacy_level: u8,
}

#[derive(Serialize)]
struct Location<'a> {
    location: &'a str,
}

impl<'a> EventSettings<'a> {
    fn written(self) -> Written<'a> {
        const MEMBERS_ONLY: u8 = 2;

        let (kind, channel_id, location) = match self.place {
            Some(Place::Stage(id)) => (Some(1), Some(id), None),
            Some(Place::Voice(id)) => (Some(2), Some(id), None),
            Some(Place::Elsewhere(location)) => (Some(3), None, Some(Location { location })),
            None => (None, None, None),
        };
        Written {
            name: self.name,
            description: self.description,
            scheduled_start_time: self.starts_at.map(IsoDate),
            scheduled_end_time: self.ends_at.map(IsoDate),
            channel_id,
            entity_metadata: location,
            entity_type: kind,
            status: self.status.map(|status| status as u8),
            image: self.image,
            privacy_level: MEMBERS_ONLY,
        }
    }
}

/// An event as Discord has it now.
#[derive(Deserialize)]
pub struct Planned {
    pub id: String,
    status: u8,
    entity_metadata: Option<Where>,
}

#[derive(Deserialize)]
struct Where {
    location: Option<String>,
}

impl Planned {
    pub fn status(&self) -> Option<Status> {
        Status::of(self.status)
    }

    /// Where it happens, when it isn't in a channel.
    pub fn location(&self) -> Option<&str> {
        self.entity_metadata.as_ref()?.location.as_deref()
    }
}

/// The event, `None` when it is gone.
pub async fn read(guild_id: &str, event_id: &str) -> Result<Option<Planned>, DiscordError> {
    match as_bot(&path_of(guild_id, event_id)?).await {
        Ok(event) => Ok(Some(event)),
        Err(DiscordError::Refused(404)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Plans an event; gives its identifier.
pub async fn create(
    guild_id: &str,
    event: EventSettings<'_>,
    reason: &str,
) -> Result<String, DiscordError> {
    let path = events_of(guild_id)?;
    let answer = change(Method::POST, &path, &event.written(), reason).await?;
    Ok(answer_of::<Planned>(answer).await?.id)
}

pub async fn edit(
    guild_id: &str,
    event_id: &str,
    event: EventSettings<'_>,
    reason: &str,
) -> Result<(), DiscordError> {
    let path = path_of(guild_id, event_id)?;
    change(Method::PATCH, &path, &event.written(), reason).await?;
    Ok(())
}

/// Removes an event; one already gone is no failure.
pub async fn remove(guild_id: &str, event_id: &str) -> Result<(), DiscordError> {
    match remove_at(&path_of(guild_id, event_id)?, "").await {
        Ok(()) | Err(DiscordError::Refused(404)) => Ok(()),
        Err(error) => Err(error),
    }
}

fn events_of(guild_id: &str) -> Result<String, DiscordError> {
    Ok(format!(
        "/guilds/{}/scheduled-events",
        checked_id(guild_id)?
    ))
}

fn path_of(guild_id: &str, event_id: &str) -> Result<String, DiscordError> {
    Ok(format!(
        "{}/{}",
        events_of(guild_id)?,
        checked_id(event_id)?
    ))
}
