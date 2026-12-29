//! The funnel of the members who came over the period: stayed more than a
//! week, first message, active at 7 days, active at 30 days. The last two
//! steps only count the members who came long enough ago. Under it, the same
//! funnel by invitation source.
use runique::prelude::*;

use super::growth::source_label;
use guild_analytics::headcount::arrival_funnel;
use server_analytics_frame::{
    drawing::{chart_card::written_number, parts::share_of},
    overview::Ask,
};
use tools::{
    answers::route_answers::{query_in, read_answer},
    writing::translated_texts::{decimal, percent, text, text_with},
};

/// What the bot answers to `/analytics/audience/funnel`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    channel_ignored: bool,
    overall: Steps,
    by_source: Vec<Source>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Steps {
    joined: f64,
    stayed: f64,
    first_message: f64,
    eligible7: f64,
    active7: f64,
    eligible30: f64,
    active30: f64,
    median_days_to_first_message: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Source {
    key: String,
    label: Option<String>,
    kind: String,
    #[serde(flatten)]
    steps: Steps,
}

/// What `components/analytics/funnel.html` shows.
#[derive(Serialize)]
pub struct Funnel {
    channel_ignored: bool,
    /// Nobody came over the period.
    is_empty: bool,
    steps: Vec<Step>,
    median: String,
    sources: Vec<Row>,
}

#[derive(Serialize)]
struct Step {
    label: String,
    count: String,
    /// Against the members who could reach it; none for the first step.
    rate: String,
    /// The length of its bar, in percent.
    width: f64,
    hint: Option<String>,
}

#[derive(Serialize)]
struct Row {
    label: String,
    joined: String,
    stayed: String,
    first: String,
    active7: String,
    active30: String,
    median: String,
}

/// `None` when the statistics can't be read.
pub async fn load(ask: &Ask<'_>) -> Option<Funnel> {
    let path = format!("/analytics/audience/funnel?{}", ask.settings.query());
    let answer = read_answer::<Answer>(async {
        arrival_funnel::read(
            ask.visit.engine(),
            ask.visit.member.clone(),
            query_in(&path)?,
        )
        .await
    })
    .await?;
    let all = &answer.overall;
    let step = |label: &str, count: f64, base: f64, hint: Option<String>| {
        let rate = rate(count, base);
        Step {
            label: text(label),
            count: written_number(count),
            rate: rate_text(rate),
            width: rate.unwrap_or_default().max(1.5),
            hint,
        }
    };
    let eligible = |count: f64| {
        Some(text_with(
            "anx_funnel_eligible",
            &[("count", &written_number(count))],
        ))
    };
    Some(Funnel {
        channel_ignored: answer.channel_ignored,
        is_empty: all.joined == 0.0,
        steps: vec![
            Step {
                label: text("anx_funnel_joined"),
                count: written_number(all.joined),
                rate: String::new(),
                width: 100.0,
                hint: None,
            },
            step(
                "anx_funnel_stayed",
                all.stayed,
                all.joined,
                Some(text("anx_funnel_stayed_hint")),
            ),
            step(
                "anx_funnel_first",
                all.first_message,
                all.joined,
                Some(text("anx_funnel_first_hint")),
            ),
            step(
                "anx_funnel_active7",
                all.active7,
                all.eligible7,
                eligible(all.eligible7),
            ),
            step(
                "anx_funnel_active30",
                all.active30,
                all.eligible30,
                eligible(all.eligible30),
            ),
        ],
        median: written_delay(all.median_days_to_first_message),
        sources: answer
            .by_source
            .iter()
            .map(|source| {
                let steps = &source.steps;
                Row {
                    label: source_label(&source.kind, source.label.as_deref(), &source.key),
                    joined: written_number(steps.joined),
                    stayed: rate_text(rate(steps.stayed, steps.joined)),
                    first: rate_text(rate(steps.first_message, steps.joined)),
                    active7: rate_text(rate(steps.active7, steps.eligible7)),
                    active30: rate_text(rate(steps.active30, steps.eligible30)),
                    median: written_delay(steps.median_days_to_first_message),
                }
            })
            .collect(),
    })
}

/// `count` in percent of `base`; none out of nothing.
fn rate(count: f64, base: f64) -> Option<f64> {
    (base > 0.0).then(|| share_of(count, base))
}

fn rate_text(rate: Option<f64>) -> String {
    rate.map_or_else(|| "–".to_string(), |rate| percent(rate, 0))
}

/// The days before a first message: « the same day » under one.
fn written_delay(days: Option<f64>) -> String {
    match days {
        None => "–".to_string(),
        Some(days) if days < 1.0 => text("anx_funnel_same_day"),
        Some(days) => text_with(
            "anx_fact_days",
            &[("count", &decimal((days * 10.0).round() / 10.0, 1))],
        ),
    }
}
