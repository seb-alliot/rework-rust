//! The sanctions of the period, by kind and by member.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    FIRST_LINES,
    bot_answers::{Legacy, Totals},
    trends::TREND_COLOR,
};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use server_analytics_frame::drawing::{chart_card::written_number, dates::instant};
use tools::{
    figures::charts::{Chart, Kind, Plot, Series},
    writing::translated_texts::{date_and_time, text, text_with},
};

#[derive(Serialize)]
pub(super) struct Audit {
    kinds: Vec<KindTile>,
    pub(super) total: String,
    trend: Option<Chart>,
    pub(super) moderators: Vec<Counted>,
    pub(super) sanctioned: Vec<Counted>,
    recent: Vec<Recent>,
    /// The lines shown before « see more ».
    first_lines: usize,
}

/// A kind of sanction, its count and its arc of the ring.
#[derive(Serialize)]
struct KindTile {
    label: String,
    value: String,
    /// `warn`, `kick`, `ban` or `timeout`.
    tone: &'static str,
    /// The length of its arc and where it starts, out of 100.
    arc: f64,
    starts: f64,
}

/// A member and how many sanctions they gave or got.
#[derive(Serialize)]
pub(super) struct Counted {
    pub(super) member: ShownMember,
    /// As the first lines say it, then the number alone.
    label: String,
    pub(super) count: String,
    /// What the search and the sorting read.
    pub(super) name: String,
    volume: f64,
}

#[derive(Serialize)]
struct Recent {
    target: ShownMember,
    kind: String,
    /// `ban`, `kick`, `timeout`, `warn` or `other`.
    tone: &'static str,
    reason: String,
    date: String,
    moderator: ShownMember,
    name: String,
    volume: f64,
}

pub(super) fn audit(legacy: &Legacy, members: &MemberFiles<'_>, zone: &Tz) -> Audit {
    let totals = legacy.totals.as_ref();
    let count = |read: fn(&Totals) -> Option<f64>| totals.and_then(read).unwrap_or_default();
    let counts = [
        ("d4_mod_warnings", "warn", count(|totals| totals.warns)),
        ("d4_mod_kicks", "kick", count(|totals| totals.kicks)),
        ("d4_mod_bans", "ban", count(|totals| totals.bans)),
        (
            "d4_mod_timeouts",
            "timeout",
            count(|totals| totals.timeouts),
        ),
    ];
    let total: f64 = counts.iter().map(|(_, _, count)| count).sum();
    let mut starts = 0.0;
    let kinds = counts
        .iter()
        .map(|(label, tone, count)| {
            let arc = if total > 0.0 {
                count / total * 100.0
            } else {
                0.0
            };
            let tile = KindTile {
                label: text(label),
                value: written_number(*count),
                tone,
                arc,
                starts,
            };
            starts += arc;
            tile
        })
        .collect();
    let trend = &legacy.daily_trend;
    Audit {
        kinds,
        total: written_number(total),
        trend: (!trend.is_empty()).then(|| {
            Plot {
                color: TREND_COLOR,
                names: trend
                    .iter()
                    .map(|day| day_then_month(&day.date_key))
                    .collect(),
                series: vec![Series {
                    label: text("d4_mod_sanctions"),
                    kind: Kind::Main,
                    values: trend
                        .iter()
                        .map(|day| Some(day.sanctions.unwrap_or_default()))
                        .collect(),
                }],
                range: None,
                has_bars: false,
                written: &written_number,
            }
            .draw()
        }),
        moderators: legacy
            .top_moderators
            .iter()
            .map(|top| {
                counted(
                    members.show(
                        &top.user_id,
                        top.moderator_tag.as_deref(),
                        top.avatar_url.as_deref(),
                    ),
                    "d4_count_actions",
                    top.count,
                )
            })
            .collect(),
        sanctioned: legacy
            .top_sanctioned_members
            .iter()
            .map(|top| {
                counted(
                    members.show(
                        &top.target_user_id,
                        top.target_tag.as_deref(),
                        top.avatar_url.as_deref(),
                    ),
                    "d4_count_sanctions",
                    top.count,
                )
            })
            .collect(),
        recent: legacy
            .recent_sanctions
            .iter()
            .map(|sanction| {
                let at = sanction.created_at.as_deref().and_then(instant);
                let target = members.show(
                    &sanction.target_user_id,
                    sanction.target_tag.as_deref(),
                    sanction.target_avatar_url.as_deref(),
                );
                let reason = sanction.reason.clone().filter(|reason| !reason.is_empty());
                Recent {
                    name: format!(
                        "{} {}",
                        target.name.to_lowercase(),
                        reason.as_deref().unwrap_or_default().to_lowercase()
                    ),
                    target,
                    tone: match sanction.kind.as_str() {
                        "BAN" | "TEMP_BAN" => "ban",
                        "KICK" => "kick",
                        "TIMEOUT" => "timeout",
                        "WARN" => "warn",
                        _ => "other",
                    },
                    kind: sanction.kind.clone(),
                    reason: reason.unwrap_or_else(|| text("d4_no_reason_specified")),
                    date: at
                        .as_ref()
                        .map(|at| date_and_time(at, zone))
                        .unwrap_or_default(),
                    moderator: members.show(
                        &sanction.moderator_user_id,
                        sanction.moderator_tag.as_deref(),
                        sanction.moderator_avatar_url.as_deref(),
                    ),
                    volume: at.map_or(0.0, |at| at.timestamp_millis() as f64),
                }
            })
            .collect(),
        first_lines: FIRST_LINES,
    }
}

fn counted(member: ShownMember, label: &str, count: f64) -> Counted {
    Counted {
        name: member.name.to_lowercase(),
        member,
        label: text_with(label, &[("count", &written_number(count))]),
        count: written_number(count),
        volume: count,
    }
}

/// `2026-12-21`, or `2026-12-21 14`, as `21/12`.
fn day_then_month(key: &str) -> String {
    match (key.get(8..10), key.get(5..7)) {
        (Some(day), Some(month)) => format!("{day}/{month}"),
        _ => key.to_string(),
    }
}
