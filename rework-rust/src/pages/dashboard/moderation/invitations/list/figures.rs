//! The figures of a link: its uses, who stayed, its state.
use std::collections::{HashMap, HashSet};

use runique::chrono::{DateTime, Utc};
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::sources_tab::Source;
use crate::saved::{Invite, Listed};
use tools::writing::translated_texts::{day, decimal, number, text, text_with};

/// An invitation without arrivals for longer sleeps.
pub(super) const DORMANT_DAYS: i64 = 30;

/// An invitation with what it brought.
pub struct Counted<'a> {
    pub invite: &'a Invite,
    pub joined: i64,
    pub left: i64,
    pub retention: i64,
    pub last_joined: Option<DateTime<Utc>>,
    pub inviter_suspended: bool,
}

pub fn counted(listed: &Listed) -> Vec<Counted<'_>> {
    let usage: HashMap<&str, _> = listed
        .invite_usage
        .iter()
        .filter_map(|usage| Some((usage.invite_code.as_deref()?, usage)))
        .collect();
    let suspended: HashSet<&str> = listed
        .suspended_inviters
        .iter()
        .map(|suspended| suspended.user_id.as_str())
        .collect();
    listed
        .invitations
        .iter()
        .map(|invite| {
            let usage = usage.get(invite.code.as_str());
            let joined = usage.map_or(0, |usage| usage.count.all);
            let left = usage.map_or(0, |usage| usage.count.left);
            Counted {
                invite,
                joined,
                left,
                retention: retention(joined, left),
                last_joined: usage.and_then(|usage| usage.max.joined_at),
                inviter_suspended: invite
                    .inviter_id
                    .as_deref()
                    .is_some_and(|id| suspended.contains(id)),
            }
        })
        .collect()
}

pub(super) fn retention(joined: i64, left: i64) -> i64 {
    if joined > 0 {
        ((joined - left) as f64 / joined as f64 * 100.0).round() as i64
    } else {
        0
    }
}

/// `success` from 70 %, `warning` from 40 %.
pub(super) fn retention_tone(retention: i64) -> &'static str {
    if retention >= 70 {
        "success"
    } else if retention >= 40 {
        "warning"
    } else {
        "danger"
    }
}

pub fn status_of(invite: &Invite) -> &'static str {
    if invite.is_deleted {
        "deleted"
    } else if invite.is_suspended {
        "suspended"
    } else if invite.expires_at.is_some_and(|at| at < Utc::now()) {
        "expired"
    } else {
        "active"
    }
}

pub(super) fn status_label(status: &str) -> String {
    text(match status {
        "deleted" => "iv_status_deleted",
        "suspended" => "iv_status_suspended",
        "expired" => "iv_status_expired",
        _ => "iv_status_active",
    })
}

pub(super) fn status_tone(status: &str) -> &'static str {
    match status {
        "deleted" => "danger",
        "suspended" => "warning",
        "expired" => "neutral",
        _ => "success",
    }
}

/// `il y a 5 min`, then hours, days, and the date past a month.
pub fn relative(at: Option<DateTime<Utc>>, zone: &Tz) -> String {
    let Some(at) = at else {
        return text("iv_never");
    };
    let minutes = (Utc::now() - at).num_minutes().max(1);
    let hours = minutes / 60;
    let days = hours / 24;
    if minutes < 60 {
        text_with("iv_ago_min", &[("n", &minutes.to_string())])
    } else if hours < 24 {
        text_with("iv_ago_hours", &[("n", &hours.to_string())])
    } else if days < 30 {
        text_with("iv_ago_days", &[("n", &days.to_string())])
    } else {
        day(&at, zone)
    }
}

pub(super) fn date(at: Option<DateTime<Utc>>, zone: &Tz) -> String {
    at.map_or_else(|| text("iv_never"), |at| day(&at, zone))
}

#[derive(Serialize)]
pub struct Figures {
    pub(super) invites: String,
    sources: String,
    coverage: String,
    joins: String,
    pub(super) retention: String,
}

pub fn figures(listed: &Listed, invites: &[Counted], sources: &[Source]) -> Figures {
    let total = listed.summary.total_joined;
    let tracked: i64 = sources.iter().map(|source| source.joined).sum();
    Figures {
        invites: number(invites.len() as i64),
        sources: number(sources.len() as i64),
        coverage: format!("{}%", share(tracked, total)),
        joins: number(total),
        retention: format!("{}%", retention(total, listed.summary.total_left)),
    }
}

pub(super) fn share(part: i64, whole: i64) -> i64 {
    if whole > 0 {
        (part as f64 / whole as f64 * 100.0).round() as i64
    } else {
        0
    }
}

pub(super) fn instant(at: Option<DateTime<Utc>>) -> String {
    at.map(|at| at.to_rfc3339_opts(runique::chrono::SecondsFormat::Millis, true))
        .unwrap_or_default()
}

/// `12,5 %`, or `–` without a value.
pub fn optional_percent(value: Option<f64>) -> String {
    value.map_or_else(
        || "–".to_string(),
        |value| format!("{} %", decimal(value, 1)),
    )
}
