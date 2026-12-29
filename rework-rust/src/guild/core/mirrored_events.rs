//! The event planned on Discord that goes with a giveaway, a lottery, a tournament or
//! an event of the server: the members see it with its countdown, and Discord reminds
//! those interested. It is always elsewhere than in a voice channel.
//!
//! Nothing here fails for its caller: without the right to create events, the module
//! lives without its own.
// Bot: mirrorEvent.ts and mirrorEventPlan.ts.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use base_database::db::now;
use base_discord::{
    DiscordError,
    server_content::scheduled_events::{self, EventSettings, Place, Planned, Status},
};
use base_writing::sent_values::{cut_text, length};

const LONGEST_NAME: usize = 100;
const LONGEST_PLACE: usize = 100;
const LONGEST_DESCRIPTION: usize = 1000;
/// Discord refuses a start already gone by: what the request may take.
const MARGIN: TimeDelta = TimeDelta::minutes(1);

/// The event wanted on Discord.
pub struct Mirrored {
    pub name: String,
    pub description: String,
    pub place: String,
    pub starts_at: NaiveDateTime,
    pub ends_at: NaiveDateTime,
    /// Already begun, even before its hour.
    pub is_live: bool,
    /// Its cover, written `data:image/png;base64,…`; without one, the one there stays.
    pub image: Option<String>,
}

/// What an event tells: what it is about, and the message it leads to.
pub struct Told<'a> {
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub guild_id: &'a str,
    pub channel_id: Option<&'a str>,
    pub channel_name: &'a str,
    pub message_id: Option<&'a str>,
}

impl Mirrored {
    /// An event about a message, whose link is never cut.
    pub fn leading_to(told: &Told<'_>, starts_at: NaiveDateTime, lasts: TimeDelta) -> Self {
        let mut link = format!("https://discord.com/channels/{}", told.guild_id);
        for id in [told.channel_id, told.message_id].into_iter().flatten() {
            link.push('/');
            link.push_str(id);
        }
        let left = LONGEST_DESCRIPTION.saturating_sub(length(&link) + 2);
        let text = cut_text(told.description.unwrap_or_default().trim(), left);
        let description = match text {
            "" => link,
            text => format!("{text}\n\n{link}"),
        };
        Self {
            name: cut_text(told.title.trim(), LONGEST_NAME).to_string(),
            description,
            place: format!("#{}", told.channel_name),
            starts_at,
            ends_at: starts_at + lasts,
            is_live: false,
            image: None,
        }
    }

    fn texts(&self) -> EventSettings<'_> {
        EventSettings {
            name: Some(&self.name),
            description: Some(cut_text(&self.description, LONGEST_DESCRIPTION)),
            image: self.image.as_deref(),
            ..EventSettings::default()
        }
    }

    fn place(&self) -> Place<'_> {
        Place::Elsewhere(cut_text(&self.place, LONGEST_PLACE))
    }

    /// The texts that change on the event already there. Its place is only sent when it
    /// is another one.
    fn texts_over(&self, there: &Planned) -> EventSettings<'_> {
        let is_same = there.location() == Some(cut_text(&self.place, LONGEST_PLACE));
        EventSettings {
            place: (!is_same).then(|| self.place()),
            ..self.texts()
        }
    }

    fn is_upcoming(&self) -> bool {
        !self.is_live && self.starts_at > now() + MARGIN
    }
}

/// The first moment Discord still takes for `wanted`.
pub fn not_gone_by(wanted: NaiveDateTime) -> NaiveDateTime {
    Ord::max(wanted, now() + MARGIN)
}

fn not_done(what: &str, error: &DiscordError) {
    tracing::warn!(%error, "événement planifié non {what}");
}

/// Plans the event; gives its identifier, `None` when Discord refused it.
pub async fn create(guild_id: &str, wanted: &Mirrored) -> Option<String> {
    let settings = EventSettings {
        starts_at: Some(wanted.starts_at),
        ends_at: Some(wanted.ends_at),
        place: Some(wanted.place()),
        ..wanted.texts()
    };
    match scheduled_events::create(guild_id, settings, "").await {
        Ok(event_id) => Some(event_id),
        Err(error) => {
            // Most often: the bot may not create events.
            not_done("créé", &error);
            None
        }
    }
}

/// Removes the event, if there is one.
pub async fn remove(guild_id: &str, event_id: Option<&str>) {
    let Some(event_id) = event_id.filter(|id| !id.is_empty()) else {
        return;
    };
    if let Err(error) = scheduled_events::remove(guild_id, event_id).await {
        not_done("supprimé", &error);
    }
}

/// Brings Discord's event to the one `wanted`, `None` for no event at all.
///
/// `save` keeps its new identifier, and answers `false` when what it belongs to changed
/// meanwhile: the event just created is then taken away, not to be left alone.
pub async fn follow<S>(
    guild_id: &str,
    current_id: Option<&str>,
    wanted: Option<&Mirrored>,
    save: impl Fn(Option<String>) -> S,
) where
    S: Future<Output = Result<bool, DbErr>>,
{
    let there = match read(guild_id, current_id).await {
        Ok(there) => there,
        Err(error) => return not_done("mis à jour", &error),
    };
    let Some(wanted) = wanted else {
        if let Some(there) = there {
            remove(guild_id, Some(&there.id)).await;
            kept(save(None)).await;
        }
        return;
    };

    let is_active = |there: &Planned| there.status() == Some(Status::Active);
    // One already live never goes back to being planned.
    let replaced = there
        .as_ref()
        .filter(|there| is_active(there) && wanted.is_upcoming());
    match (&there, replaced) {
        (Some(there), None) => {
            if let Err(error) = change(guild_id, there, wanted, is_active(there)).await {
                not_done("mis à jour", &error);
            }
        }
        (_, replaced) => {
            if let Some(replaced) = replaced {
                remove(guild_id, Some(&replaced.id)).await;
            }
            if wanted.is_upcoming()
                && let Some(event_id) = create(guild_id, wanted).await
                && !kept(save(Some(event_id.clone()))).await
            {
                remove(guild_id, Some(&event_id)).await;
            }
        }
    }
}

/// Whether the identifier was kept.
async fn kept(saved: impl Future<Output = Result<bool, DbErr>>) -> bool {
    match saved.await {
        Ok(is_kept) => is_kept,
        Err(error) => {
            tracing::warn!(%error, "événement planifié non retenu");
            false
        }
    }
}

/// The event on Discord; `None` once it is over, called off or gone.
async fn read(guild_id: &str, event_id: Option<&str>) -> Result<Option<Planned>, DiscordError> {
    let Some(event_id) = event_id.filter(|id| !id.is_empty()) else {
        return Ok(None);
    };
    let there = scheduled_events::read(guild_id, event_id).await?;
    let is_open =
        |there: &Planned| matches!(there.status(), Some(Status::Scheduled | Status::Active));
    Ok(there.filter(is_open))
}

/// Starts it, moves its dates or only its texts, by where both events are.
async fn change(
    guild_id: &str,
    there: &Planned,
    wanted: &Mirrored,
    is_active: bool,
) -> Result<(), DiscordError> {
    let mut settings = wanted.texts_over(there);
    if wanted.is_live {
        settings.ends_at = Some(wanted.ends_at);
        settings.status = (!is_active).then_some(Status::Active);
    } else if !is_active && wanted.is_upcoming() {
        settings.starts_at = Some(wanted.starts_at);
        settings.ends_at = Some(wanted.ends_at);
    }
    scheduled_events::edit(guild_id, &there.id, settings, "").await
}
