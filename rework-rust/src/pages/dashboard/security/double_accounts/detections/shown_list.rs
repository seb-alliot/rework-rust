//! The list filtered, sorted and drawn.
use chrono::{DateTime, Utc};
use runique::prelude::*;

use super::detection::Detection;
use pages_core::dashboard::shared::{
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub(super) struct Shown {
    pub(super) id: String,
    member: ShownMember,
    /// `None` without evidence.
    pub(super) score: Option<i64>,
    pub(super) risk: &'static str,
    pub(super) is_on_server: bool,
    handle: String,
    age: String,
    pub(super) alts: Vec<ShownMember>,
    /// The first alt, linked by the button.
    first_alt: Option<String>,
    pub(super) reasons: Vec<ShownReason>,
    more: String,
    report: String,
}

#[derive(Serialize)]
pub(super) struct ShownReason {
    pub(super) score: i64,
    pub(super) label: String,
}

/// An unknown value stays last, whichever the direction; equal ones go by score.
pub(super) fn sort_by(found: &mut [Detection], sort: &str, ascending: bool) {
    let time = |date: &Option<DateTime<Utc>>| date.map(|date| date.timestamp_millis());
    found.sort_by(|a, b| {
        let order = match sort {
            "name" => Some(a.name().to_lowercase().cmp(&b.name().to_lowercase())),
            _ => {
                let value = |d: &Detection| match sort {
                    "accountAge" => d.account_age_ms,
                    "joined" => time(&d.guild_joined_at),
                    "lastSeen" => time(&d.last_seen_at),
                    "messages" => Some(d.message_count),
                    _ => Some(d.score()),
                };
                match (value(a), value(b)) {
                    (None, None) => Some(std::cmp::Ordering::Equal),
                    (None, _) => return std::cmp::Ordering::Greater,
                    (_, None) => return std::cmp::Ordering::Less,
                    (Some(a), Some(b)) => Some(a.cmp(&b)),
                }
            }
        };
        let order = order.unwrap_or(std::cmp::Ordering::Equal);
        let order = if ascending { order } else { order.reverse() };
        order.then_with(|| b.score().cmp(&a.score()))
    });
}

/// How old the account was on arrival, in the page's language: the bot writes
/// it in French only.
pub fn age_label(milliseconds: Option<i64>) -> String {
    let Some(milliseconds) = milliseconds else {
        return text("mcm_unknown_f");
    };
    let seconds = (milliseconds / 1000).max(1);
    let (days, hours, minutes) = (seconds / 86400, seconds % 86400 / 3600, seconds % 3600 / 60);
    let unit = |count: i64, name: &str| {
        text_with(
            &format!("da_age_{name}_{}", if count > 1 { "many" } else { "one" }),
            &[("count", &count.to_string())],
        )
    };
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(unit(days, "day"));
    }
    if hours > 0 {
        parts.push(unit(hours, "hour"));
    }
    if minutes > 0 {
        parts.push(unit(minutes, "minute"));
    }
    if parts.is_empty() {
        parts.push(unit(seconds % 60, "second"));
    }
    parts.join(" ")
}

pub(super) fn alts_of(detection: &Detection, members: &MemberFiles<'_>) -> Vec<ShownMember> {
    detection
        .suspected_alts
        .iter()
        .map(|alt| {
            let name = format!("@{}", alt.username.as_deref().unwrap_or(&alt.user_id));
            members.show(&alt.user_id, Some(&name), alt.avatar_url.as_deref())
        })
        .collect()
}

pub(super) fn shown_detection(d: &Detection, members: &MemberFiles<'_>, report: &str) -> Shown {
    let reasons = d
        .evidence
        .as_ref()
        .map_or(&[][..], |evidence| &evidence.reasons[..]);
    Shown {
        id: d.id.clone(),
        member: members.show(&d.id, Some(d.name()), d.avatar_url.as_deref()),
        score: d.evidence.as_ref().map(|evidence| evidence.total_score),
        risk: d.risk(),
        is_on_server: d.is_on_server,
        handle: format!(
            "@{} · {}",
            d.username.clone().unwrap_or_else(|| text("da_unknown")),
            d.id
        ),
        age: age_label(d.account_age_ms),
        alts: alts_of(d, members),
        first_alt: d.suspected_alts.first().map(|alt| alt.user_id.clone()),
        reasons: reasons
            .iter()
            .take(2)
            .map(|reason| ShownReason {
                score: reason.score,
                label: d.said(&reason.label),
            })
            .collect(),
        more: if reasons.len() > 2 {
            text_with(
                "da_more_signals",
                &[("count", &(reasons.len() - 2).to_string())],
            )
        } else {
            String::new()
        },
        report: format!("{report}{}", d.id),
    }
}
