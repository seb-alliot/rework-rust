//! The life of a ticket: opened, taken, passed to another team, closed, opened
//! again, archived, brought back, deleted. Other modules open and close tickets
//! through here.
mod approvals;
pub mod archiving;
pub mod auto_assignment;
pub mod buttons;
pub mod claiming;
pub mod close_requests;
pub mod closing;
pub mod deleting;
pub mod deletion_locks;
pub mod finding;
pub mod macro_actions;
pub mod notices;
pub mod opening;
pub mod panel_types;
pub mod pauses;
pub mod quotas;
pub mod ready_texts;
pub mod renaming;
pub mod reopening;
pub mod restoring;
pub mod review;
mod review_card;
pub mod roles;
pub mod satisfaction_survey;
mod single_change;
pub mod staff_notes;
mod state_names;
pub mod support_hours;
pub mod ticket_channel;
pub mod transcript_writing;
pub mod transferring;
pub mod welcome;

pub use panel_types::Room;
pub use roles::is_ticket_staff;

use std::fmt;

use runique::{prelude::*, translation::Lang};

use crate::{records::journal, setup::settings::TicketSettings};
use base_bot::told::business_events::{TicketStep, TicketTold};
use base_database::{db::now, server_part::ServerPart};
use base_discord::{
    DiscordError, Refusal,
    requests::messages::{self, Embed, Message},
    server_content::{emojis::Emojis, server},
};
use entities_support::ticket::{ActiveModel, Model};

/// Who acts on a ticket.
#[derive(Clone, Copy)]
pub struct Actor<'a> {
    pub id: &'a str,
    pub username: &'a str,
}

impl<'a> Actor<'a> {
    /// The member signed in; `unnamed` stands for a name the session lost.
    pub fn signed_in(id: &'a str, username: &'a str, unnamed: &'a str) -> Self {
        let username = if username.is_empty() {
            unnamed
        } else {
            username
        };
        Self { id, username }
    }
}

/// Why a step of a ticket didn't go through.
#[derive(Debug)]
pub enum NotDone {
    /// A rule stands in the way: the text is written for who asked.
    Refused(String),
    /// Something broke: the text is for the logs.
    Failed(String),
}

impl fmt::Display for NotDone {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(why) | Self::Failed(why) => out.write_str(why),
        }
    }
}

impl From<DbErr> for NotDone {
    fn from(error: DbErr) -> Self {
        Self::Failed(error.to_string())
    }
}

impl From<DiscordError> for NotDone {
    fn from(error: DiscordError) -> Self {
        Self::Failed(error.to_string())
    }
}

impl From<Refusal> for NotDone {
    fn from(refusal: Refusal) -> Self {
        Self::Failed(refusal.in_full())
    }
}

/// The bot's text under `key`.
pub(crate) fn said(lang: &Lang, key: &str) -> String {
    lang.get(&format!("bot.{key}")).into_owned()
}

/// The bot's text under `key`, with these values in it.
pub(crate) fn said_with(lang: &Lang, key: &str, values: &[(&str, &str)]) -> String {
    replaced(&said(lang, key), values)
}

/// `text` with its `{names}` replaced, those it doesn't know left as they are. In
/// one go: a value a member wrote may hold braces too.
pub(crate) fn replaced(text: &str, values: &[(&str, &str)]) -> String {
    let mut written = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let (before, opened) = rest.split_at(start);
        written.push_str(before);
        let known = opened.find('}').and_then(|end| {
            let name = &opened[1..end];
            let value = values.iter().find(|(known, _)| *known == name);
            value.map(|(_, value)| (end, *value))
        });
        rest = match known {
            Some((end, value)) => {
                written.push_str(value);
                &opened[end + 1..]
            }
            None => {
                written.push('{');
                &opened[1..]
            }
        };
    }
    written.push_str(rest);
    written
}

/// An embed dated now.
pub fn embed(title: String, description: String, color: u32) -> Embed {
    Embed {
        title,
        description: Some(description),
        color,
        timestamp: journal::timestamp(now()),
        ..Embed::default()
    }
}

/// What the bot says once something is done.
// Bot: embeds.ts, `successEmbed`: its foot is always in French.
pub async fn success(title: String, description: String) -> Embed {
    assistant(":ktb_check:", title, description, journal::SUCCESS).await
}

// Bot: embeds.ts, `errorEmbed`.
pub async fn failure(title: String, description: String) -> Embed {
    assistant(":ktb_cross:", title, description, journal::DANGER).await
}

async fn assistant(emoji: &str, title: String, description: String, color: u32) -> Embed {
    let mark = Emojis::of_discord().await.draw(emoji);
    Embed {
        footer: Some(said(&Lang::from("fr"), "x11_embeds_footer_assistant")),
        ..embed(format!("{mark} {title}"), description, color)
    }
}

/// Writes to a member alone, a button telling which server it comes from.
pub async fn tell_member(
    guild_id: &str,
    lang: &Lang,
    user_id: &str,
    message: Message,
) -> Result<(), Refusal> {
    let name = match server::server(guild_id).await {
        Ok(known) => (*known).as_ref().map(|server| server.name.clone()),
        Err(_) => None,
    };
    let name = name.unwrap_or_else(|| said(lang, "y3_patch_server_fallback"));
    let sent_from = said_with(lang, "y3_patch_sent_from", &[("server", &name)]);
    messages::tell(user_id, message, &sent_from).await?;
    Ok(())
}

/// The settings of the server of a ticket; a server without any refuses the step
/// with the text under `key`.
async fn settings_of(
    engine: &AEngine,
    guild_id: &str,
    lang: &Lang,
    key: &str,
) -> Result<TicketSettings, NotDone> {
    let settings = TicketSettings::of_server(&engine.db, guild_id).await?;
    settings.ok_or_else(|| NotDone::Refused(said(lang, key)))
}

/// Forgets what was planned for the ticket: its closing request, its reminder of
/// inactivity, its pause.
// Bot: ticketCloseRequestService.ts, `RESET_AUTOMATIONS`.
pub fn forget_automations(ticket: &mut ActiveModel) {
    forget_close_request(ticket);
    ticket.inactivity_alert_sent = Set(false);
    ticket.inactivity_alert_at = Set(None);
    ticket.paused = Set(false);
    ticket.paused_until = Set(None);
    ticket.paused_by_id = Set(None);
}

/// Forgets that the staff asked to close the ticket: its member wrote again, or answered.
// Bot: ticketCloseRequestService.ts, `CLEAR_CLOSE_REQUEST`.
pub fn forget_close_request(ticket: &mut ActiveModel) {
    ticket.close_requested_at = Set(None);
    ticket.close_requested_by_id = Set(None);
    ticket.close_request_reason = Set(None);
    ticket.close_request_auto_hours = Set(None);
    ticket.close_request_message_id = Set(None);
}

/// Takes the ticket out of the archives.
pub(crate) fn forget_archives(ticket: &mut ActiveModel) {
    ticket.archived_by_id = Set(None);
    ticket.archived_by_name = Set(None);
    ticket.archived_at = Set(None);
    ticket.archived_from_category_id = Set(None);
}

/// The channel of the ticket on its own server. In private messages the thread is
/// the staff's, and a relayed ticket lives on the server of the staff.
// Bot: ticketGuildChannel.ts.
pub fn own_channel(ticket: &Model) -> Option<&str> {
    if ticket.mode == "DM" || ticket.staff_server_guild_id.is_some() {
        return None;
    }
    ticket.channel_id.as_deref().or(ticket.thread_id.as_deref())
}

/// The ticket, as the events about it tell it.
pub(crate) fn told(ticket: &Model) -> TicketTold {
    TicketTold {
        ticket_id: ticket.id.to_string(),
        user_id: ticket.user_id.clone(),
        user_tag: ticket.username.clone(),
        channel_id: own_channel(ticket).map(str::to_string),
        ticket_type_id: ticket.ticket_type_id.clone(),
        ticket_type_label: ticket.ticket_type_label.clone(),
        subject: ticket.reason.clone(),
        anonymous: Some(ticket.is_anonymous),
    }
}

// Bot: ticketService.ts, `publishTicketLifecycle`.
pub(crate) fn step(ticket: &Model, actor_id: &str) -> TicketStep {
    TicketStep {
        ticket: told(ticket),
        actor_id: actor_id.to_string(),
        claimed_by_id: ticket.claimed_by_id.clone(),
        priority: ticket.priority.clone(),
        tags: ticket.tags.clone().unwrap_or_default(),
    }
}
