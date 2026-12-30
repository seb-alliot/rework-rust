//! What the log of the staff says of a confession, and where it may say it.
use runique::prelude::tracing;
use runique::translation::Lang;

use super::{WARNING, revealing, staff_group, staff_removal};
use crate::{
    posts::{
        Place, Target,
        channels::{log_apart, private_log},
        said,
    },
    settings::Settings,
};
use base_discord::requests::messages::{
    self, Embed, Message,
    components::{Button, Component, Style},
};
use base_writing::sent_values::cut_text;

const SUCCESS: u32 = 0x57f287;
const DANGER: u32 = 0xed4245;
/// Discord refuses a longer one.
const LONGEST_LINE: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::posts) enum State {
    Pending,
    Published,
    Refused,
    Reported,
}

impl State {
    fn look(self) -> (u32, &'static str) {
        match self {
            Self::Pending => (WARNING, "conf_state_pending"),
            Self::Published => (SUCCESS, "conf_state_published"),
            Self::Refused => (DANGER, "conf_state_refused"),
            Self::Reported => (DANGER, "conf_state_reported"),
        }
    }
}

pub(in crate::posts) struct Report<'a> {
    pub reporter_id: &'a str,
    pub reason: &'a str,
}

pub(in crate::posts) struct Entry<'a> {
    pub target: Target,
    pub state: State,
    pub title: String,
    pub content: &'a str,
    /// The message published.
    pub url: Option<String>,
    /// Only when the server shows it and the author was told so. [`journal`] still leaves
    /// it out of a log that isn't private.
    pub author_id: Option<&'a str>,
    pub is_sensitive: bool,
    pub report: Option<Report<'a>>,
}

impl Entry<'_> {
    pub(in crate::posts) fn message(&self, lang: Lang) -> Message {
        let target = &self.target;
        let (color, state) = self.state.look();
        let mut status = said(lang, state);
        if self.is_sensitive {
            status = format!("{status} · {}", said(lang, "conf_sensitive"));
        }
        let mut parts = vec![
            Component::text(format!("### {}\n-# {status}", self.title)),
            Component::text(self.content),
        ];
        if let Some(report) = &self.report {
            let label = said(lang, "conf_log_reporter");
            let reason = on_one_line(report.reason);
            let by = report.reporter_id;
            parts.push(Component::text(format!("**{label}** <@{by}>\n> {reason}")));
        }
        if let Some(author_id) = self.author_id {
            let label = said(lang, "conf_log_author");
            parts.push(Component::text(format!("**{label}** <@{author_id}>")));
        }

        let button = |style, action: &str, label: &str| {
            Button::new(style, target.custom_id(action), said(lang, label))
        };
        let mut buttons = match self.state {
            State::Pending => vec![
                button(Style::Success, "approve", "conf_btn_approve"),
                button(Style::Danger, "refuse", "conf_btn_refuse"),
            ],
            State::Reported => vec![button(Style::Danger, "delete", "conf_btn_delete")],
            State::Published | State::Refused => Vec::new(),
        };
        let view = self.url.as_deref();
        buttons.extend(view.map(|url| Button::link(url, said(lang, "conf_btn_view"))));
        let mut actions = Vec::new();
        if self.state == State::Published {
            actions.push(staff_removal(lang, target));
        }
        actions.push(revealing(lang, target));
        parts.extend(Component::actions(
            buttons,
            vec![staff_group(lang, actions)],
        ));
        Message::components(vec![Component::container(Some(color), parts)])
    }
}

/// A line under the mark of a quotation: a new one would leave it.
fn on_one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Writes the entry in the log; `false` when it couldn't be. An old setting may name a
/// public log: what is already published goes there, without its author, but neither a
/// report nor a text that waits.
pub(in crate::posts) async fn journal(
    place: Place<'_>,
    settings: &Settings,
    mut entry: Entry<'_>,
) -> bool {
    let guild_id = place.guild_id;
    let channel = match private_log(guild_id, settings).await {
        Some(private) => Some(private),
        None if entry.report.is_none() && entry.state != State::Pending => {
            entry.author_id = None;
            log_apart(guild_id, settings).await
        }
        None => None,
    };
    let Some(channel) = channel else {
        return false;
    };
    match messages::post(&channel.id, &entry.message(place.lang)).await {
        Ok(_) => true,
        Err(error) => {
            tracing::warn!(%error, guild_id, "journal des confessions injoignable");
            false
        }
    }
}

/// Writes what the staff did in the log, and why where only the staff reads it. Never in
/// the channel of the confessions.
pub(in crate::posts) async fn staff_line(
    place: Place<'_>,
    settings: &Settings,
    line: String,
    reason: Option<&str>,
) {
    let guild_id = place.guild_id;
    let (channel, line) = match (private_log(guild_id, settings).await, reason) {
        (Some(private), Some(reason)) => {
            let line = format!("{line}\n> {}", on_one_line(reason));
            (Some(private), line)
        }
        (Some(private), None) => (Some(private), line),
        (None, _) => (log_apart(guild_id, settings).await, line),
    };
    let Some(channel) = channel else {
        return;
    };
    let message = Message::embed(Embed {
        description: Some(cut_text(&line, LONGEST_LINE).to_string()),
        color: WARNING,
        ..Embed::default()
    });
    if let Err(error) = messages::post(&channel.id, &message).await {
        tracing::warn!(%error, guild_id, "journal des confessions injoignable");
    }
}
