//! What a ticket closed says: why it was rejected, whether it may be restored, and the
//! lock that keeps it from being deleted.

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::bot_answers::Detail;
use tools::writing::translated_texts::{day, text, text_with};

#[derive(Serialize)]
pub(super) struct Rejected {
    notice: String,
    reason: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Restore {
    label: String,
    is_off: bool,
    reason: String,
    limits: Option<String>,
}

/// The lock that keeps the ticket from being deleted, until when and by whom.
pub(super) fn lock_text(detail: &Detail, zone: &Tz) -> Option<String> {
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

pub(super) fn restore_of(detail: &Detail) -> Restore {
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

pub(super) fn rejected_of(detail: &Detail) -> Rejected {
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
