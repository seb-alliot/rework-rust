//! The choice of a channel, with a button that makes one: a new server may have none
//! that fits. For the component `onboarding_channel_picker`.
use runique::prelude::*;

use crate::{PATH, server_content::is_about};
use forms_server_settings::NewChannel;
use tools::{
    forms::form_choices::Choice,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

/// What `channel_picker.js` says.
const SAID: &[&str] = &[
    "onb_channel_create_failed",
    "onb_channel_created",
    "onb_channel_reused",
];

/// What a step asks a channel for. The texts are names of `locales/`.
pub struct AskedChannel {
    /// The id of its list.
    pub id: &'static str,
    /// What the bot makes one for: `logs`, `staffAlerts` or `drops`.
    pub purpose: &'static str,
    pub label: &'static str,
    /// Empty for none.
    pub hint: &'static str,
    /// Said when none is picked.
    pub none: &'static str,
    /// Said by the button that makes one.
    pub create: &'static str,
    /// What the name of a channel that fits holds, in small letters.
    pub words: &'static [&'static str],
}

#[derive(Serialize)]
pub struct ChannelPicker {
    /// Where one is asked for, and with which form.
    address: String,
    form: &'static str,
    id: &'static str,
    purpose: &'static str,
    label: String,
    hint: String,
    none: String,
    create: String,
    creating: String,
    channels: Vec<Choice>,
    /// The first whose name fits, empty without any.
    suggested: String,
    /// Makes one only when none is picked, not even the one suggested.
    makes_only_first: bool,
    said: &'static Texts,
}

impl ChannelPicker {
    pub fn of(guild_id: &str, asked: &AskedChannel, channels: Vec<Choice>) -> Self {
        let suggested = channels
            .iter()
            .find(|channel| is_about(&channel.name, asked.words))
            .map(|channel| channel.id.clone())
            .unwrap_or_default();
        Self {
            address: link_to(guild_id, PATH) + "/channel",
            form: NewChannel::NAME,
            id: asked.id,
            purpose: asked.purpose,
            label: text(asked.label),
            hint: if asked.hint.is_empty() {
                String::new()
            } else {
                text(asked.hint)
            },
            none: text(asked.none),
            create: text(asked.create),
            creating: text("obx_creating"),
            channels,
            suggested,
            makes_only_first: false,
            said: kept_texts(SAID),
        }
    }

    /// For a step that can't go on without one: the first of the server when no name
    /// fits, and the button only without any.
    pub fn required(mut self) -> Self {
        if self.suggested.is_empty()
            && let Some(first) = self.channels.first()
        {
            self.suggested.clone_from(&first.id);
        }
        self.makes_only_first = true;
        self
    }
}
