//! The announcement, and the reward that goes with it.
use runique::prelude::*;

use super::{
    bot_answers::Settings,
    overview::{Mark, member_marks},
};
use dashboard_frame::layout::page_frame::Shell;
use guild_birthdays::formulaires::{BirthdaySettings, extra_message_field};
use tools::{
    forms::form_choices::Choice,
    writing::translated_texts::{text, text_with},
};

/// What the bot colors the calendar with, until the server picks a color.
const USUAL_COLOR: &str = "#F47FFF";

#[derive(Serialize)]
pub(super) struct Announcement {
    pub(super) channels: Vec<Choice>,
    hours: Vec<Hour>,
    color: String,
    longest: usize,
    most_extras: usize,
    /// The messages drawn along with the main one, each with a field of its own.
    extras: Vec<ExtraMessage>,
    message_hint: String,
    extra_hint: String,
    dm_hint: String,
    dm_placeholder: String,
    /// What can be put in a message.
    member_marks: Vec<Mark>,
    group_marks: Vec<Mark>,
    example: Example,
}

#[derive(Serialize)]
pub(super) struct ExtraMessage {
    pub(super) field: String,
    pub(super) value: String,
}

#[derive(Serialize)]
struct Hour {
    value: u32,
    label: String,
}

/// Whom the preview celebrates.
#[derive(Serialize)]
struct Example {
    name: String,
    server: String,
    users: String,
}

#[derive(Serialize)]
pub(super) struct Rewards {
    pub(super) roles: Vec<Choice>,
    pub(super) items: Vec<Choice>,
    pub(super) largest_gift: i32,
    pub(super) largest_boost: f64,
    pub(super) boost_hint: String,
}

pub(super) fn hour_name(hour: u32) -> String {
    format!("{hour:02}:00")
}

pub(super) fn placeholder_mark(token: &'static str, label: &str) -> Mark {
    Mark {
        token,
        label: text(label),
    }
}

impl Announcement {
    pub(super) fn of(settings: &Settings, channels: Vec<Choice>, shell: &Shell) -> Self {
        let longest = BirthdaySettings::LONGEST_MESSAGE.to_string();
        let most_extras = BirthdaySettings::MOST_EXTRA_MESSAGES.to_string();
        let server = shell.server_name();
        let name = shell.member_name();
        Self {
            channels,
            hours: (0..24)
                .map(|hour| Hour {
                    value: hour,
                    label: hour_name(hour),
                })
                .collect(),
            color: settings
                .embed_color
                .clone()
                .unwrap_or_else(|| USUAL_COLOR.to_string()),
            longest: BirthdaySettings::LONGEST_MESSAGE,
            most_extras: BirthdaySettings::MOST_EXTRA_MESSAGES,
            extras: settings
                .extra_messages
                .iter()
                .enumerate()
                .map(|(at, message)| ExtraMessage {
                    field: extra_message_field(at),
                    value: message.clone(),
                })
                .collect(),
            message_hint: text_with("bdy_message_hint", &[("max", &longest)]),
            extra_hint: text_with("bdy_extra_hint", &[("max", &most_extras)]),
            dm_hint: text_with("bdy_dm_message_hint", &[("max", &longest)]),
            dm_placeholder: text_with("bdy_dm_message_placeholder", &[("server", server)]),
            member_marks: member_marks(),
            group_marks: vec![
                placeholder_mark("{users}", "bdy_var_users"),
                placeholder_mark("{serveur}", "bdy_var_server"),
            ],
            example: Example {
                users: text_with("bdy_preview_users", &[("user", &format!("@{name}"))]),
                name: name.to_string(),
                server: server.to_string(),
            },
        }
    }
}
