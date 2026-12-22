//! Boosts: the level of the server, the curve of the boosts and boosters, who
//! boosts now and who stopped, the journal of the starts and stops, and what
//! is missing to unlock perks (counted by `components/analytics/boosts.js`).
use std::collections::HashMap;

use chrono::Utc;
use runique::prelude::*;

use super::{
    chart_card::{SERIES, written_number},
    dates::{days_between, instant, written_day},
    overview::Ask,
};
use crate::pages::dashboard::shared::{
    charts::{Chart, Layer, lines},
    form_choices::{self, Identity},
    measures::Figure,
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{short_day, text, text_with},
};

/// The boosts each level of a server asks, as Discord sets them.
const TIER_THRESHOLDS: [f64; 4] = [0.0, 2.0, 7.0, 14.0];
/// The boosts a Nitro subscription holds.
const BOOSTS_PER_NITRO: f64 = 2.0;
/// The members the bot names at once.
const NAMED_AT_ONCE: usize = 100;

/// What each level unlocks.
const PERKS: [(&str, u8, &str); 19] = [
    ("emoji_100", 1, "boost_perk_emoji_100"),
    ("stickers_15", 1, "boost_perk_stickers_15"),
    ("audio_128", 1, "boost_perk_audio_128"),
    ("stream_720", 1, "boost_perk_stream_720"),
    ("animated_icon", 1, "boost_perk_animated_icon"),
    ("invite_background", 1, "boost_perk_invite_background"),
    ("emoji_150", 2, "boost_perk_emoji_150"),
    ("stickers_30", 2, "boost_perk_stickers_30"),
    ("audio_256", 2, "boost_perk_audio_256"),
    ("stream_1080", 2, "boost_perk_stream_1080"),
    ("banner", 2, "boost_perk_banner"),
    ("upload_50", 2, "boost_perk_upload_50"),
    ("role_icons", 2, "boost_perk_role_icons"),
    ("emoji_250", 3, "boost_perk_emoji_250"),
    ("stickers_60", 3, "boost_perk_stickers_60"),
    ("audio_384", 3, "boost_perk_audio_384"),
    ("vanity_url", 3, "boost_perk_vanity_url"),
    ("animated_banner", 3, "boost_perk_animated_banner"),
    ("upload_100", 3, "boost_perk_upload_100"),
];

/// What the bot answers to `/analytics/boosts`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    boost_count: f64,
    tier: f64,
    booster_count: f64,
    started: f64,
    stopped: f64,
    avg_current_days: Option<f64>,
    avg_ended_days: Option<f64>,
    series: Vec<Point>,
    boosters: Vec<Booster>,
    former_boosters: Vec<Former>,
    events: Vec<Event>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Point {
    date: String,
    boost_count: Option<f64>,
    booster_count: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Booster {
    user_id: String,
    since: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Former {
    user_id: String,
    since: Option<String>,
    ended_at: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Event {
    user_id: String,
    #[serde(rename = "type")]
    kind: String,
    at: String,
    since: Option<String>,
}

/// What `components/analytics/boosts.html` shows.
#[derive(Serialize)]
pub struct Boosts {
    figures: Vec<Figure>,
    chart: Chart,
    /// The boosts now, and what each level asks: the script counts from them.
    boost_count: f64,
    next: String,
    /// Empty at level 0.
    margin: String,
    tiers: Vec<Tier>,
    boosters: Vec<Line>,
    filters: Vec<Filter>,
    events: Vec<EventLine>,
    former: Vec<Line>,
}

#[derive(Serialize)]
struct Tier {
    tier: u8,
    needs: f64,
    legend: String,
    reached: bool,
    perks: Vec<Perk>,
}

#[derive(Serialize)]
struct Perk {
    id: &'static str,
    label: String,
}

#[derive(Serialize)]
struct Line {
    member: ShownMember,
    meta: String,
}

#[derive(Serialize)]
struct Filter {
    /// Empty for every event.
    value: &'static str,
    label: String,
    count: String,
}

#[derive(Serialize)]
struct EventLine {
    member: ShownMember,
    /// `START` or `STOP`.
    kind: String,
    is_stop: bool,
    what: String,
    date: String,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Option<Boosts> {
    let path = format!("/analytics/boosts?days={}", ask.settings.days());
    let answer = ask.visit.ask_bot::<Answer>(&path).await?;
    let named = names(ask, &answer).await;
    let show = |id: &str| {
        let identity = named.get(id);
        members.show(
            id,
            identity.map(|identity| identity.display_name.as_str()),
            identity.and_then(|identity| identity.avatar_url.as_deref()),
        )
    };
    let zone = ask.zone;
    let now = Utc::now();
    let date =
        |iso: &str| instant(iso).map_or_else(|| "-".to_string(), |at| written_day(&at, zone));
    let tier = answer.tier.clamp(0.0, 3.0) as usize;
    let written = |value: f64| written_number(value);
    Some(Boosts {
        figures: vec![
            Figure::new("boost_kpi_boosts", written_number(answer.boost_count)).hint(text_with(
                "boost_tier_label",
                &[("tier", &tier.to_string())],
            )),
            Figure::new("boost_kpi_boosters", written_number(answer.booster_count)),
            Figure::new(
                "boost_kpi_movements",
                format!(
                    "+{} / −{}",
                    written_number(answer.started),
                    written_number(answer.stopped)
                ),
            )
            .hint(text("boost_kpi_movements_hint")),
            Figure::new(
                "boost_kpi_avg_current",
                written_days(answer.avg_current_days),
            )
            .hint(answer.avg_ended_days.map_or_else(String::new, |days| {
                text_with(
                    "boost_kpi_avg_ended",
                    &[("days", &written_days(Some(days)))],
                )
            })),
        ],
        chart: lines(
            answer
                .series
                .iter()
                .map(|point| short_day(&point.date))
                .collect(),
            vec![
                Layer {
                    label: text("boost_series_boosts"),
                    color: SERIES[0],
                    values: answer
                        .series
                        .iter()
                        .map(|point| point.boost_count.unwrap_or_default())
                        .collect(),
                },
                Layer {
                    label: text("boost_series_boosters"),
                    color: SERIES[1],
                    values: answer
                        .series
                        .iter()
                        .map(|point| point.booster_count.unwrap_or_default())
                        .collect(),
                },
            ],
            &written,
        ),
        boost_count: answer.boost_count,
        next: if tier < 3 {
            let missing = missing_boosts(answer.boost_count, tier + 1);
            text_with(
                "boost_calc_next",
                &[
                    ("tier", &(tier + 1).to_string()),
                    ("boosts", &written_number(missing)),
                    (
                        "people",
                        &written_number((missing / BOOSTS_PER_NITRO).ceil()),
                    ),
                ],
            )
        } else {
            text("boost_calc_max")
        },
        margin: match reached_tier(answer.boost_count) {
            0 => String::new(),
            reached => text_with(
                "boost_margin",
                &[
                    (
                        "count",
                        &written_number(answer.boost_count - TIER_THRESHOLDS[reached]),
                    ),
                    ("tier", &(tier as i64 - 1).to_string()),
                ],
            ),
        },
        tiers: (1..=3u8)
            .map(|level| Tier {
                tier: level,
                needs: TIER_THRESHOLDS[level as usize],
                legend: format!(
                    "{} · {}",
                    text_with("boost_tier_label", &[("tier", &level.to_string())]),
                    text_with(
                        "boost_tier_needs",
                        &[("boosts", &TIER_THRESHOLDS[level as usize].to_string())]
                    ),
                ),
                reached: tier >= level as usize,
                perks: PERKS
                    .iter()
                    .filter(|(_, perk_tier, _)| *perk_tier == level)
                    .map(|(id, _, label)| Perk {
                        id,
                        label: text(label),
                    })
                    .collect(),
            })
            .collect(),
        boosters: answer
            .boosters
            .iter()
            .map(|booster| Line {
                member: show(&booster.user_id),
                meta: format!(
                    "{} · {}",
                    text_with("boost_since", &[("date", &date(&booster.since))]),
                    written_days(instant(&booster.since).map(|since| days_between(&since, &now))),
                ),
            })
            .collect(),
        filters: vec![
            Filter {
                value: "",
                label: text("boost_filter_all"),
                count: written_number(answer.events.len() as f64),
            },
            Filter {
                value: "START",
                label: text("boost_filter_start"),
                count: written_number(answer.started),
            },
            Filter {
                value: "STOP",
                label: text("boost_filter_stop"),
                count: written_number(answer.stopped),
            },
        ],
        events: answer
            .events
            .iter()
            .map(|event| {
                let is_stop = event.kind == "STOP";
                EventLine {
                    member: show(&event.user_id),
                    kind: event.kind.clone(),
                    is_stop,
                    what: if is_stop {
                        let lasted = event
                            .since
                            .as_deref()
                            .and_then(instant)
                            .zip(instant(&event.at))
                            .map(|(since, at)| days_between(&since, &at));
                        text_with("boost_event_stop", &[("days", &written_days(lasted))])
                    } else {
                        text("boost_event_start")
                    },
                    date: date(&event.at),
                }
            })
            .collect(),
        former: answer
            .former_boosters
            .iter()
            .map(|former| {
                let ended = text_with("boost_ended", &[("date", &date(&former.ended_at))]);
                let lasted = former
                    .since
                    .as_deref()
                    .and_then(instant)
                    .zip(instant(&former.ended_at))
                    .map(|(since, ended_at)| days_between(&since, &ended_at));
                Line {
                    member: show(&former.user_id),
                    meta: match lasted {
                        Some(days) => format!("{ended} · {}", written_days(Some(days))),
                        None => ended,
                    },
                }
            })
            .collect(),
    })
}

/// The names of everyone the view lists, asked a hundred at a time.
async fn names(ask: &Ask<'_>, answer: &Answer) -> HashMap<String, Identity> {
    let mut ids: Vec<&str> = answer
        .boosters
        .iter()
        .map(|booster| booster.user_id.as_str())
        .chain(
            answer
                .former_boosters
                .iter()
                .map(|former| former.user_id.as_str()),
        )
        .chain(answer.events.iter().map(|event| event.user_id.as_str()))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let mut named = HashMap::new();
    for batch in ids.chunks(NAMED_AT_ONCE) {
        named.extend(form_choices::members(ask.visit, batch).await);
    }
    named
}

fn written_days(days: Option<f64>) -> String {
    days.map_or_else(
        || "-".to_string(),
        |days| text_with("boost_days", &[("count", &written_number(days))]),
    )
}

/// The level `boosts` boosts reach.
fn reached_tier(boosts: f64) -> usize {
    (1..=3)
        .rev()
        .find(|tier| boosts >= TIER_THRESHOLDS[*tier])
        .unwrap_or(0)
}

/// The boosts still needed for `tier`.
fn missing_boosts(boosts: f64, tier: usize) -> f64 {
    (TIER_THRESHOLDS[tier.min(3)] - boosts.max(0.0)).max(0.0)
}
