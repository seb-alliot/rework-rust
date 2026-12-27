//! The ticket opened: its conversation and what is needed to answer it.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    LOCK_DURATIONS, Reader,
    bot_answers::{Detail, DetailAnswer, PageConfig, Row},
    composer::{Composer, composer_of},
    properties::{Side, side_of},
    wording::{status_label, tone_of},
};
use crate::{PATH, macros::types_of};
use dashboard_frame::visit::member_visit::Visit;
use tools::{
    discord::discord_conversation::ShownMessage,
    forms::form_choices::Choice,
    page::page_links::link_to,
    writing::translated_texts::{day, text, text_with},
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
struct Rejected {
    notice: String,
    reason: Option<String>,
}

#[derive(Serialize)]
struct Restore {
    label: String,
    is_off: bool,
    reason: String,
    limits: Option<String>,
}

#[derive(Serialize)]
struct Offered {
    value: &'static str,
    label: String,
    is_on: bool,
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn open(
    visit: &Visit,
    reader: &Reader<'_>,
    zone: &Tz,
    answer: DetailAnswer,
    row: Option<Row>,
    config: Option<&PageConfig>,
    known_tags: Vec<String>,
    list: &str,
) -> Opened {
    let DetailAnswer {
        ticket: detail,
        conversation,
    } = answer;
    let ticket = &detail.row;
    let me = &visit.member.session;
    let status = ticket.status.as_str();
    let is_active = matches!(status, "OPEN" | "CLAIMED");
    let is_done = matches!(status, "CLOSED" | "ARCHIVED");
    let has_channel = detail
        .channel_id
        .as_deref()
        .is_some_and(|id| !id.is_empty());
    let lock_text = lock_text(&detail, zone);
    let overclaims = status == "CLAIMED"
        && ticket.claimed_by_id.as_deref() != Some(me.user_id.as_str())
        && config
            .and_then(|config| config.ticket_allow_overclaim)
            .unwrap_or(true)
        && config.and_then(|config| config.ticket_overclaim_permission.as_deref()) != Some("NONE");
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
    let mut transfers = config
        .filter(|_| is_active && !is_direct)
        .map(|config| types_of(&config.ticket_types))
        .unwrap_or_default();
    transfers.retain(|kind| ticket.ticket_type_id.as_ref() != Some(&kind.id));
    let title = title_of(ticket);
    let restore = (ticket.transcript_id.is_some() && is_done).then(|| restore_of(&detail));
    let messages = conversation.shown(zone);
    let has_member = !ticket.user_id.is_empty();
    let side = if has_member {
        Some(side_of(visit, reader, zone, &detail, row.as_ref(), known_tags, list).await)
    } else {
        None
    };
    let composer = if is_active {
        Some(composer_of(visit, reader, &detail, config).await)
    } else {
        None
    };
    Opened {
        id: ticket.id.clone(),
        writes: written_at(visit, &ticket.id),
        title,
        status: ticket.status.clone(),
        status_label: status_label(status),
        tone: tone_of(status),
        mode,
        is_locked: lock_text.is_some(),
        lock: lock_text,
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
        messages,
        composer,
        is_closed: is_done,
        side,
        restore,
        lock_durations: LOCK_DURATIONS
            .into_iter()
            .map(|(value, label)| Offered {
                value,
                label: text(label),
                is_on: value == "2592000000",
            })
            .collect(),
    }
}

pub(super) fn written_at(visit: &Visit, ticket_id: &str) -> String {
    format!("{}/inbox/{ticket_id}", link_to(visit.guild_id(), PATH))
}

/// The lock that keeps the ticket from being deleted, until when and by whom.
fn lock_text(detail: &Detail, zone: &Tz) -> Option<String> {
    // A lock whose end is past no longer holds, whatever the flag says.
    let lock = detail
        .deletion_locked
        .then_some(detail.deletion_locked_until)
        .filter(|until| until.is_none_or(|until| until > Utc::now()));
    lock.map(|until| {
        let mut parts = vec![
            text("e1_tickets_lock_banner"),
            match until {
                Some(until) => text_with("e1_tickets_lock_until", &[("date", &day(&until, zone))]),
                None => text("e1_tickets_lock_permanent"),
            },
        ];
        if let Some(name) = detail
            .deletion_locked_by_name
            .as_deref()
            .filter(|name| !name.is_empty())
        {
            parts.push(text_with("e1_tickets_lock_by", &[("name", name)]));
        }
        parts.join(" · ")
    })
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

fn restore_of(detail: &Detail) -> Restore {
    let restore_max = detail.reopen_max;
    let left = restore_max.map(|max| max - detail.restore_count);
    Restore {
        label: match (restore_max, left) {
            (Some(max), Some(left)) => text_with(
                "e1_tickets_btn_restore",
                &[("left", &left.to_string()), ("max", &max.to_string())],
            ),
            _ => text("e1_tickets_btn_restore_unlimited"),
        },
        is_off: left.is_some_and(|left| left <= 0),
        reason: restore_max
            .map(|max| {
                text_with(
                    "e1_tickets_restore_limit_tooltip",
                    &[("max", &max.to_string())],
                )
            })
            .unwrap_or_default(),
        limits: restore_max.map(|max| {
            text_with(
                "e1_tickets_restore_limits_title",
                &[
                    ("remaining", &(max - detail.restore_count).to_string()),
                    ("max", &max.to_string()),
                ],
            )
        }),
    }
}

fn rejected_of(detail: &Detail) -> Rejected {
    Rejected {
        notice: text_with(
            "e1_tickets_rejected_notice",
            &[(
                "name",
                detail
                    .reviewed_by_name
                    .as_deref()
                    .filter(|name| !name.is_empty())
                    .unwrap_or("-"),
            )],
        ),
        reason: detail
            .rejection_reason
            .as_deref()
            .filter(|reason| !reason.is_empty())
            .map(|reason| text_with("e1_tickets_rejected_reason", &[("reason", reason)])),
    }
}
