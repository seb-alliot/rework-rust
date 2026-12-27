//! The ticket opened: its conversation and what is needed to answer it.
use std::collections::BTreeSet;

use runique::prelude::*;

use super::{
    LOCK_DURATIONS, Reader,
    bot_answers::{DetailAnswer, PageConfig, Row, Sla},
    composer::{Composer, read_macros},
    properties::Side,
    side_answers::SideAnswers,
    ticket_ends::{Rejected, Restore, lock_text, rejected_of, restore_of},
    wording::{status_label, tone_of},
};
use crate::{PATH, macros::types_of};
use dashboard_frame::visit::member_visit::Visit;
use tools::{
    discord::discord_conversation::ShownMessage, forms::form_choices::Choice,
    page::page_links::link_to, writing::translated_texts::text,
};

#[derive(Serialize)]
pub(super) struct Opened {
    pub(super) id: String,
    /// Where what is done with it is sent.
    writes: String,
    title: String,
    pub(super) status: String,
    status_label: String,
    pub(super) tone: &'static str,
    pub(super) mode: Option<String>,
    lock: Option<String>,
    is_locked: bool,
    claims: bool,
    overclaims: bool,
    closes: bool,
    /// The other kinds of tickets it may go on as.
    transfers: Vec<Choice>,
    /// Closed or archived, with a channel still there.
    reopens: bool,
    deletes: bool,
    /// What deleting it does.
    deletion: String,
    is_archived: bool,
    is_pending: bool,
    rejected: Option<Rejected>,
    has_member: bool,
    messages: Vec<ShownMessage>,
    composer: Option<Composer>,
    is_closed: bool,
    side: Option<Side>,
    restore: Option<Restore>,
    lock_durations: Vec<Offered>,
}

#[derive(Serialize)]
struct Offered {
    value: &'static str,
    label: String,
    is_on: bool,
}

/// What the list says around the ticket opened.
pub(super) struct Around<'a> {
    /// `None` when the bot doesn't answer.
    pub(super) config: Option<PageConfig>,
    pub(super) sla: Option<Sla>,
    /// The tags of the tickets listed.
    pub(super) known_tags: BTreeSet<String>,
    /// The address of the list.
    pub(super) list: &'a str,
}

/// Whether the member may take it from who has it.
fn overclaims(ticket: &Row, me: &str, config: Option<&PageConfig>) -> bool {
    let allows = config.and_then(|config| config.ticket_allow_overclaim);
    let permission = config.and_then(|config| config.ticket_overclaim_permission.as_deref());
    ticket.status == "CLAIMED"
        && ticket.claimed_by_id.as_deref() != Some(me)
        && allows.unwrap_or(true)
        && permission != Some("NONE")
}

pub(super) async fn open(reader: &Reader<'_>, answer: DetailAnswer, around: Around<'_>) -> Opened {
    let DetailAnswer {
        ticket: detail,
        conversation,
    } = answer;
    let Around { config, sla, .. } = around;
    let ticket = &detail.row;
    let status = ticket.status.as_str();
    let is_active = matches!(status, "OPEN" | "CLAIMED");
    let is_done = matches!(status, "CLOSED" | "ARCHIVED");
    let has_member = !ticket.user_id.is_empty();
    let (side, macros) = tokio::join!(
        async {
            if has_member {
                Some(SideAnswers::read(reader, ticket).await)
            } else {
                None
            }
        },
        async {
            if is_active {
                read_macros(reader.visit).await
            } else {
                None
            }
        }
    );
    let channel = detail.channel_id.as_deref();
    let has_channel = channel.is_some_and(|id| !id.is_empty());
    let lock = lock_text(&detail, reader.zone);
    let me = &reader.visit.member.session.user_id;
    let overclaims = overclaims(ticket, me, config.as_ref());
    let mode = detail
        .mode
        .as_deref()
        .filter(|mode| *mode != "CHANNEL")
        .map(|mode| {
            text(if mode == "DM" {
                "e1_tickets_mode_dm"
            } else {
                "e1_tickets_mode_thread"
            })
        });
    let is_direct = detail.mode.as_deref() == Some("DM");
    let (types, profiles) = config
        .map(|config| (config.ticket_types, config.ticket_reply_profiles))
        .unwrap_or_default();
    let mut transfers = if is_active && !is_direct {
        types_of(types)
    } else {
        Vec::new()
    };
    transfers.retain(|kind| ticket.ticket_type_id.as_ref() != Some(&kind.id));
    let lock_durations = LOCK_DURATIONS.into_iter().map(|(value, label)| Offered {
        value,
        label: text(label),
        is_on: value == "2592000000",
    });
    Opened {
        writes: written_at(reader.visit, &ticket.id),
        title: title_of(ticket),
        status_label: status_label(status),
        tone: tone_of(status),
        mode,
        is_locked: lock.is_some(),
        lock,
        claims: status == "OPEN",
        overclaims,
        closes: is_active,
        transfers,
        reopens: is_done && has_channel,
        // Written from the web or by e-mail, it never had a channel.
        deletes: is_done && (has_channel || !matches!(detail.source.as_str(), "" | "DISCORD")),
        deletion: text(if has_channel {
            "e1_tickets_delete_modal_desc"
        } else {
            "tickets_delete_web_desc"
        }),
        is_archived: status == "ARCHIVED",
        is_pending: status == "PENDING",
        rejected: (status == "REJECTED").then(|| rejected_of(&detail)),
        has_member,
        messages: conversation.shown(reader.zone),
        composer: is_active.then(|| Composer::of(reader, &detail, profiles, macros)),
        is_closed: is_done,
        restore: (ticket.transcript_id.is_some() && is_done).then(|| restore_of(&detail)),
        lock_durations: lock_durations.collect(),
        id: ticket.id.clone(),
        status: ticket.status.clone(),
        side: side.map(|answers| {
            let known_tags = around.known_tags;
            Side::of(
                reader,
                detail,
                sla.as_ref(),
                known_tags,
                around.list,
                answers,
            )
        }),
    }
}

pub(super) fn written_at(visit: &Visit, ticket_id: &str) -> String {
    format!("{}/inbox/{ticket_id}", link_to(visit.guild_id(), PATH))
}

/// The reason, the kind, or who opened it.
fn title_of(ticket: &Row) -> String {
    [
        ticket.reason.as_deref(),
        ticket.ticket_type_label.as_deref(),
    ]
    .into_iter()
    .flatten()
    .find(|part| !part.is_empty())
    .map(str::to_string)
    .unwrap_or_else(|| {
        let name = if ticket.username.is_empty() {
            text("e1_tickets_user_fallback")
        } else {
            ticket.username.clone()
        };
        format!("@{name}")
    })
}
