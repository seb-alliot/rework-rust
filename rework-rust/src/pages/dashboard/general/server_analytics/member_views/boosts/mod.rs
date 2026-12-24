//! Boosts: the level of the server, the curve of the boosts and boosters, who
//! boosts now and who stopped, the journal of the starts and stops, and what
//! is missing to unlock perks (counted by `components/analytics/boosts.js`).
mod bot_answers;
mod tiers;

use std::collections::HashMap;

use chrono::Utc;
use runique::prelude::*;

use crate::{
    drawing::{
        chart_card::{SERIES, written_number},
        dates::{days_between, instant, written_day},
    },
    overview::Ask,
};
use bot_answers::Answer;
use pages_core::dashboard::shared::{
    figures::{
        charts::{Chart, Layer, lines},
        measures::Figure,
    },
    forms::form_choices::{self, Identity},
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::{short_day, text, text_with},
};
use tiers::{PERKS, Perk, TIER_THRESHOLDS, Tier, missing_boosts, reached_tier};

/// The boosts a Nitro subscription holds.
const BOOSTS_PER_NITRO: f64 = 2.0;

/// The members the bot names at once.
const NAMED_AT_ONCE: usize = 100;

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
    Some(Boosts {
        figures: figures(&answer, tier),
        chart: chart(&answer),
        boost_count: answer.boost_count,
        next: next_level(&answer, tier),
        margin: margin(&answer, tier),
        tiers: tiers_shown(tier),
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
        filters: filters(&answer),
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

fn figures(answer: &Answer, tier: usize) -> Vec<Figure> {
    vec![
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
    ]
}

fn chart(answer: &Answer) -> Chart {
    lines(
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
        &written_number,
    )
}

/// What is missing for the next level.
fn next_level(answer: &Answer, tier: usize) -> String {
    if tier < 3 {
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
    }
}

/// How many boosts may stop before a level is lost.
fn margin(answer: &Answer, tier: usize) -> String {
    match reached_tier(answer.boost_count) {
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
    }
}

fn tiers_shown(tier: usize) -> Vec<Tier> {
    (1..=3u8)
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
        .collect()
}

fn filters(answer: &Answer) -> Vec<Filter> {
    vec![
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
    ]
}
