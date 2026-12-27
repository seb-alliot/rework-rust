//! Where a new level is announced, and with what words.
use runique::{http::request::Request as Page, prelude::*};

use crate::answer::Config;
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_leveling::formulaires::LevelUpMessage;
use tools::{
    forms::form_choices::{Choice, with_missing_ids},
    writing::translated_texts::text,
};

/// In place of a channel: a message to the member alone.
const PRIVATE: &str = "DM";

#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    /// Where the member wrote.
    Origin,
    Private,
    Channel,
    /// A channel the server no longer has.
    Gone,
}

impl Place {
    /// The private message is a choice, not something left to set.
    pub fn may_create(self) -> bool {
        matches!(self, Self::Origin | Self::Gone)
    }
}

/// `channels`: `None` when Discord doesn't answer, where nothing is known to be
/// gone.
pub fn place_of(config: &Config, channels: Option<&[Choice]>) -> Place {
    match config.level_up_channel_id.as_deref() {
        None | Some("") => Place::Origin,
        Some(PRIVATE) => Place::Private,
        Some(id) => match channels {
            Some(channels) if !channels.iter().any(|channel| channel.id == id) => Place::Gone,
            _ => Place::Channel,
        },
    }
}

#[derive(Serialize)]
pub struct Announcements {
    form: LevelUpMessage,
    channel_id: String,
    channels: Vec<Choice>,
    is_gone: bool,
    may_create: bool,
    /// What the member wrote, or the message saved.
    pub message: String,
}

/// `sent`: the form that was refused.
pub async fn load(
    visit: &Visit,
    config: &Config,
    request: &Page,
    sent: Option<LevelUpMessage>,
) -> Announcements {
    let channels = server_choices::writable_channels(visit).await;
    let place = place_of(config, channels.as_deref());
    let mut choices = vec![Choice {
        id: PRIVATE.to_string(),
        name: text("lv_levelup_dm"),
    }];
    choices.extend(channels.unwrap_or_default());
    let saved = config
        .level_up_channel_id
        .as_deref()
        .filter(|id| !id.is_empty());
    Announcements {
        channels: with_missing_ids(choices, saved.into_iter(), "#"),
        channel_id: saved.unwrap_or_default().to_string(),
        is_gone: place == Place::Gone,
        may_create: place.may_create(),
        message: sent.as_ref().map_or_else(
            || config.level_up_message.clone().unwrap_or_default(),
            |sent| sent.message().to_string(),
        ),
        form: sent.unwrap_or_else(|| request.form(LevelUpMessage::NAME)),
    }
}
