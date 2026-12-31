//! What the journal of the tickets tells of each event.
use runique::{prelude::*, translation::Lang};

use super::journal::{DANGER, PRIMARY, SUCCESS, WARNING};
use crate::cycle::{Actor, said, said_with, step};
use base_bot::told::business_events::BusinessEvent;
use base_discord::requests::messages::Embed;
use entities_support::ticket::Model;

const BLACK: u32 = 0;

/// What happened to the ticket.
pub enum Event<'a> {
    Opened,
    Claimed,
    Closed,
    Reopened,
    /// With the address of its transcript, when there is one.
    Deleted(Option<&'a str>),
    Archived(Option<&'a str>),
    Unarchived,
    /// Kept from deletion, until then when there is an end.
    Locked(Option<NaiveDateTime>),
    Unlocked,
    /// Its channel took this name, at that time.
    Renamed(&'a str, NaiveDateTime),
    /// From a type to another.
    Transferred(&'a str),
}

impl Event<'_> {
    /// When it happened, for what may be told long after.
    pub(super) fn at(&self, ticket: &Model) -> Option<NaiveDateTime> {
        match self {
            Self::Renamed(_, at) => Some(*at),
            Self::Closed => ticket.closed_at,
            _ => None,
        }
    }

    /// What the automations and the outgoing webhooks hear of it.
    // Bot: ticketService.ts, `LIFECYCLE_EVENTS`.
    pub(super) fn announced(&self, ticket: &Model, actor_id: &str) -> Option<BusinessEvent> {
        let step = || step(ticket, actor_id);
        match self {
            Self::Claimed => Some(BusinessEvent::TicketClaimed(step())),
            Self::Reopened => Some(BusinessEvent::TicketReopened(step())),
            Self::Deleted(_) => Some(BusinessEvent::TicketDeleted(step())),
            Self::Archived(_) => Some(BusinessEvent::TicketArchived(step())),
            Self::Renamed(..) | Self::Transferred(_) => Some(BusinessEvent::TicketUpdated(step())),
            // Opening and closing have events of their own.
            Self::Opened | Self::Closed | Self::Unarchived | Self::Locked(_) | Self::Unlocked => {
                None
            }
        }
    }

    pub(super) fn embed(&self, lang: &Lang, ticket: &Model, actor: &Actor<'_>) -> Embed {
        let ticket_said = |key: &str| said(lang, &format!("y3_ticket_{key}"));
        let about = |key: &str, values: &[(&str, &str)]| {
            said_with(lang, &format!("y3_ticket_{key}"), values)
        };
        // In private messages, the staff answers in the thread. "null" is what the bot writes
        // when there is neither.
        let channel = ticket.channel_id.as_deref();
        let channel = channel.or(ticket.thread_id.as_deref()).unwrap_or("null");
        let in_channel = |key: &str| about(key, &[("channelId", channel), ("id", actor.id)]);
        let of_owner = |key: &str| about(key, &[("user", &ticket.username), ("id", actor.id)]);
        let by = format!("<@{}>", actor.id);
        let creator = format!("<@{}>", ticket.user_id);
        let two = |key: &str| {
            vec![
                (ticket_said("f_creator"), creator.clone(), true),
                (ticket_said(key), by.clone(), true),
            ]
        };
        let with_transcript = |mut fields: Vec<_>, key: &str, url: Option<&str>| {
            if let Some(url) = url {
                let link = about("view_transcript_link", &[("url", url)]);
                fields.push((ticket_said(key), link, false));
            }
            fields
        };

        let (title, description, color, fields) = match self {
            Self::Opened => {
                let kind = ticket.ticket_type_label.as_ref();
                let kind = kind.or(ticket.ticket_type_id.as_ref()).cloned();
                (
                    ticket_said("log_opened_title"),
                    in_channel("log_opened_desc"),
                    SUCCESS,
                    vec![
                        (
                            ticket_said("f_type"),
                            kind.unwrap_or_else(|| ticket_said("standard_ticket")),
                            true,
                        ),
                        (
                            ticket_said("f_creator"),
                            format!("{creator} ({})", ticket.username),
                            true,
                        ),
                        (ticket_said("f_reason"), ticket.reason.clone(), true),
                        (
                            ticket_said("f_description"),
                            ticket.description.clone(),
                            false,
                        ),
                    ],
                )
            }
            Self::Claimed => (
                ticket_said("log_claimed_title"),
                in_channel("log_claimed_desc"),
                WARNING,
                two("f_staff"),
            ),
            Self::Closed => (
                ticket_said("log_closed_title"),
                in_channel("log_closed_desc"),
                DANGER,
                two("f_closed_by"),
            ),
            Self::Reopened => (
                ticket_said("log_reopened_title"),
                in_channel("log_reopened_desc"),
                PRIMARY,
                two("f_reopened_by"),
            ),
            Self::Deleted(url) => (
                ticket_said("log_deleted_title"),
                of_owner("log_deleted_desc"),
                BLACK,
                with_transcript(two("f_deleted_by"), "f_public_transcript", *url),
            ),
            Self::Archived(url) => (
                ticket_said("log_archived_title"),
                of_owner("log_archived_desc"),
                WARNING,
                with_transcript(two("f_archived_by"), "transcript", *url),
            ),
            Self::Unarchived => (
                ticket_said("log_unarchived_title"),
                of_owner("log_unarchived_desc"),
                PRIMARY,
                two("f_unarchived_by"),
            ),
            Self::Locked(until) => {
                let end = until.map_or_else(
                    || ticket_said("no_expiry"),
                    |until| format!("<t:{}:f>", until.and_utc().timestamp()),
                );
                let mut fields = two("f_locked_by");
                fields.push((ticket_said("f_expiry"), end, true));
                (
                    ticket_said("log_locked_title"),
                    of_owner("log_locked_desc"),
                    WARNING,
                    fields,
                )
            }
            Self::Unlocked => (
                ticket_said("log_unlocked_title"),
                of_owner("log_unlocked_desc"),
                PRIMARY,
                two("f_unlocked_by"),
            ),
            Self::Renamed(name, _) => (
                ticket_said("log_renamed_title"),
                about(
                    "log_renamed_desc",
                    &[("channelId", channel), ("name", name), ("id", actor.id)],
                ),
                PRIMARY,
                two("f_renamed_by"),
            ),
            Self::Transferred(change) => (
                said(lang, "tkx_log_title"),
                said_with(
                    lang,
                    "tkx_log_desc",
                    &[("channel", &format!("<#{channel}>")), ("actor", &by)],
                ),
                PRIMARY,
                vec![
                    (said(lang, "tkx_log_field_creator"), creator.clone(), true),
                    (
                        said(lang, "tkx_log_field_transfer"),
                        (*change).to_string(),
                        true,
                    ),
                ],
            ),
        };
        Embed {
            title,
            description: Some(description),
            color,
            fields,
            ..Embed::default()
        }
    }
}
