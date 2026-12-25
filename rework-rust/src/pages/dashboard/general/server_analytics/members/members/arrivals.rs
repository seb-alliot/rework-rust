//! Where the arrivals come from, and what becomes of them.
use runique::prelude::*;

use super::bot_answers::{AccountAge, Link, Newcomers, SourceKind};
use dashboard_frame::people::shown_members::ShownMember;
use server_analytics_frame::drawing::chart_card::{SERIES, SERIES_NEUTRAL, written_number};
use tools::writing::translated_texts::{percent, text, text_with};

/// As `bar_list` takes it.
#[derive(Serialize)]
pub(super) struct Bar {
    pub(super) label: String,
    pub(super) value_label: String,
    pub(super) percent: f64,
    pub(super) color: String,
    pub(super) sub: String,
}

#[derive(Serialize)]
pub(super) struct Tile {
    label: String,
    hint: String,
    value: String,
}

#[derive(Serialize)]
pub(super) struct Age {
    label: String,
    value: String,
    /// In percent of the largest, 1 at least.
    fill: f64,
    /// Under a week: the young accounts.
    is_young: bool,
}

#[derive(Serialize)]
pub(super) struct LinkRow {
    pub(super) name: String,
    /// The code under the label, when it has one.
    code: Option<String>,
    is_vanity: bool,
    inviter: String,
    pub(super) joined: String,
    pub(super) retention: String,
}

#[derive(Serialize)]
pub(super) struct InviterRow {
    pub(super) rank: usize,
    pub(super) member: ShownMember,
    pub(super) still_here: String,
    pub(super) joined: String,
    pub(super) change: String,
}

pub(super) fn still_here_text(retention: f64) -> String {
    text_with("anx_mem_still_here", &[("pct", &percent(retention, 0))])
}

/// The kinds of source with arrivals, the most first.
pub(super) fn kinds(kinds: &[SourceKind]) -> Vec<Bar> {
    let mut kinds: Vec<&SourceKind> = kinds.iter().filter(|kind| kind.joined > 0.0).collect();
    kinds.sort_by(|a, b| b.joined.total_cmp(&a.joined));
    let most = kinds.first().map_or(1.0, |kind| kind.joined.max(1.0));
    kinds
        .into_iter()
        .map(|kind| {
            let (label, color) = match kind.kind.as_str() {
                "invite" => (text("anx_mem_src_invite"), SERIES[0]),
                "vanity" => (text("anx_mem_src_vanity"), SERIES[6]),
                "label" => (text("anx_mem_src_label"), SERIES[2]),
                "unknown" => (text("anx_mem_src_unknown"), SERIES_NEUTRAL),
                other => (other.to_string(), SERIES_NEUTRAL),
            };
            Bar {
                label,
                value_label: written_number(kind.joined),
                percent: kind.joined / most * 100.0,
                color: color.to_string(),
                sub: kind.retention.map_or_else(String::new, still_here_text),
            }
        })
        .collect()
}

pub(super) fn quality(newcomers: &Newcomers) -> Vec<Tile> {
    let age = &newcomers.account_age;
    let young = (age.known > 0.0).then(|| {
        let count: f64 = age
            .buckets
            .iter()
            .filter(|bucket| is_young(&bucket.key))
            .map(|bucket| bucket.count)
            .sum();
        count / age.known * 100.0
    });
    let rate = |value: Option<f64>| value.map_or_else(|| "–".to_string(), |rate| percent(rate, 0));
    let mut tiles = vec![
        Tile {
            label: text("anx_mem_newcomers"),
            hint: String::new(),
            value: written_number(newcomers.joined),
        },
        Tile {
            label: text("anx_mem_young"),
            hint: text("anx_mem_young_hint"),
            value: rate(young),
        },
    ];
    if let Some(onboarding) = &newcomers.onboarding {
        tiles.push(Tile {
            label: text("anx_mem_onboarding"),
            hint: text("anx_mem_onboarding_hint"),
            value: rate(onboarding.rate),
        });
    }
    tiles.push(Tile {
        label: text("anx_growth_quick_leave"),
        hint: text("anx_growth_quick_leave_hint"),
        value: rate(newcomers.left24h.rate),
    });
    tiles
}

fn is_young(key: &str) -> bool {
    key == "under1d" || key == "under7d"
}

/// Empty while no account age is known.
pub(super) fn ages(age: &AccountAge) -> Vec<Age> {
    if age.known <= 0.0 {
        return Vec::new();
    }
    let most = age
        .buckets
        .iter()
        .map(|bucket| bucket.count)
        .fold(1.0, f64::max);
    age.buckets
        .iter()
        .map(|bucket| Age {
            label: match bucket.key.as_str() {
                "under1d" => text("anx_tenure_1d"),
                "under7d" => text("anx_tenure_7d"),
                "under30d" => text("anx_tenure_30d"),
                "under365d" => text("anx_mem_age_year"),
                "over365d" => text("anx_mem_age_more"),
                other => other.to_string(),
            },
            value: written_number(bucket.count),
            fill: (bucket.count / most * 100.0).max(1.0),
            is_young: is_young(&bucket.key),
        })
        .collect()
}

pub(super) fn link_row(link: &Link) -> LinkRow {
    LinkRow {
        name: link.label.clone().unwrap_or_else(|| link.code.clone()),
        code: link.label.as_ref().map(|_| link.code.clone()),
        is_vanity: link.is_vanity,
        inviter: link.inviter_tag.clone().unwrap_or_else(|| "–".to_string()),
        joined: written_number(link.joined),
        retention: link
            .retention
            .map_or_else(|| "–".to_string(), |rate| percent(rate, 0)),
    }
}
