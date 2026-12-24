//! The measures a card can draw, and those of the activity.
use runique::prelude::*;

use super::written_figures::{
    ratio, relative_delta, signed_number, written_minutes, written_number, written_ratio,
};
use crate::{
    answers::{Activity, HourPoint},
    drawing::time_series::Aggregate,
};
use pages_core::dashboard::shared::writing::translated_texts::text;

/// The colors of the series, a measure keeping its own everywhere.
pub const SERIES: [&str; 8] = [
    "var(--series-1)",
    "var(--series-2)",
    "var(--series-3)",
    "var(--series-4)",
    "var(--series-5)",
    "var(--series-6)",
    "var(--series-7)",
    "var(--series-8)",
];

pub const SERIES_NEUTRAL: &str = "var(--on-surface-variant)";

/// A measure the card can draw.
pub struct Metric {
    pub id: &'static str,
    pub label: String,
    /// Its name in the picker of a phone.
    pub short: Option<String>,
    pub hint: Option<String>,
    pub color: &'static str,
    pub format: fn(f64) -> String,
    /// The total or the average of the period.
    pub value: String,
    /// In percent; `None` when there is none.
    pub delta: Option<f64>,
    /// The value of the period before.
    pub previous: Option<String>,
    pub invert: bool,
    pub aggregate: Aggregate,
    pub daily: Vec<f64>,
    pub prev_daily: Vec<f64>,
    pub hourly: Option<fn(&HourPoint) -> f64>,
    /// `messages` or `voice`: what can be split by channel.
    pub breakdown: Option<&'static str>,
    pub anomaly_key: Option<&'static str>,
    pub forecast: bool,
    /// The server's tag, beside its label.
    pub tag: Option<ServerTag>,
}

/// A server's tag as Discord shows it beside a name.
#[derive(Serialize, Clone)]
pub struct ServerTag {
    pub text: String,
    /// Empty when it has no badge.
    pub badge_url: String,
}

/// The measures of `/analytics/activity` asked by `ids`, in that order.
pub fn activity_metrics(activity: &Activity, ids: &[&str]) -> Vec<Metric> {
    let kpis = &activity.kpis;
    let series = &activity.series;
    let daily = |read: fn(&crate::answers::Day) -> f64| series.iter().map(read).collect::<Vec<_>>();
    ids.iter()
        .filter_map(|id| match *id {
            "messages" => Some(Metric {
                id: "messages",
                label: text("anx_metric_messages"),
                short: None,
                hint: None,
                color: SERIES[0],
                format: written_number,
                value: written_number(kpis.messages.value),
                delta: relative_delta(kpis.messages.value, kpis.messages.previous),
                previous: Some(written_number(kpis.messages.previous)),
                invert: false,
                aggregate: Aggregate::Sum,
                daily: daily(|day| day.messages),
                prev_daily: daily(|day| day.prev_messages),
                hourly: Some(|point| point.messages),
                breakdown: Some("messages"),
                anomaly_key: Some("messages"),
                forecast: true,
                tag: None,
            }),
            "active" => Some(Metric {
                id: "active",
                label: text("anx_metric_active"),
                short: Some(text("anx_short_active")),
                hint: Some(text("anx_metric_active_hint")),
                color: SERIES[6],
                format: written_ratio,
                value: written_number(kpis.active_members.value),
                delta: relative_delta(kpis.active_members.value, kpis.active_members.previous),
                previous: Some(written_number(kpis.active_members.previous)),
                invert: false,
                aggregate: Aggregate::Average,
                daily: daily(|day| day.active_members),
                prev_daily: daily(|day| day.prev_active_members),
                hourly: Some(|point| point.active_members),
                breakdown: None,
                anomaly_key: None,
                forecast: false,
                tag: None,
            }),
            "per-active" => {
                let now = ratio(kpis.messages.value, kpis.active_members.value);
                let before = ratio(kpis.messages.previous, kpis.active_members.previous);
                Some(Metric {
                    id: "per-active",
                    label: text("anx_metric_per_active"),
                    short: None,
                    hint: Some(text("anx_metric_per_active_hint")),
                    color: SERIES[4],
                    format: written_ratio,
                    value: written_ratio(now),
                    delta: relative_delta(now, before),
                    previous: Some(written_ratio(before)),
                    invert: false,
                    aggregate: Aggregate::Average,
                    daily: daily(|day| ratio(day.messages, day.active_members)),
                    prev_daily: daily(|day| ratio(day.prev_messages, day.prev_active_members)),
                    hourly: Some(|point| ratio(point.messages, point.active_members)),
                    breakdown: None,
                    anomaly_key: None,
                    forecast: false,
                    tag: None,
                })
            }
            "net-joins" => Some(Metric {
                id: "net-joins",
                label: text("anx_metric_net_joins"),
                short: Some(text("anx_short_net_joins")),
                hint: Some(text("anx_metric_net_joins_hint")),
                color: SERIES[3],
                format: written_number,
                value: signed_number(kpis.net_joins.value),
                delta: (kpis.net_joins.previous > 0.0)
                    .then(|| relative_delta(kpis.net_joins.value, kpis.net_joins.previous))
                    .flatten(),
                previous: Some(signed_number(kpis.net_joins.previous)),
                invert: false,
                aggregate: Aggregate::Sum,
                daily: daily(|day| day.joined - day.left),
                prev_daily: daily(|day| day.prev_joined - day.prev_left),
                hourly: None,
                breakdown: None,
                anomaly_key: None,
                forecast: false,
                tag: None,
            }),
            "voice" if activity.voice_available => Some(Metric {
                id: "voice",
                label: text("anx_metric_voice"),
                short: Some(text("anx_short_voice")),
                hint: None,
                color: SERIES[2],
                format: written_minutes,
                value: written_minutes(kpis.voice_minutes.value),
                delta: relative_delta(kpis.voice_minutes.value, kpis.voice_minutes.previous),
                previous: Some(written_minutes(kpis.voice_minutes.previous)),
                invert: false,
                aggregate: Aggregate::Sum,
                daily: daily(|day| day.voice_minutes),
                prev_daily: daily(|day| day.prev_voice_minutes),
                hourly: Some(|point| point.voice_minutes),
                breakdown: Some("voice"),
                anomaly_key: Some("voiceMinutes"),
                forecast: true,
                tag: None,
            }),
            "voice-per-active" if activity.voice_available => {
                let now = ratio(kpis.voice_minutes.value, kpis.active_members.value);
                let before = ratio(kpis.voice_minutes.previous, kpis.active_members.previous);
                Some(Metric {
                    id: "voice-per-active",
                    label: text("anx_metric_voice_per_active"),
                    short: None,
                    hint: Some(text("anx_metric_voice_per_active_hint")),
                    color: SERIES[4],
                    format: written_minutes,
                    value: written_minutes(now),
                    delta: relative_delta(now, before),
                    previous: Some(written_minutes(before)),
                    invert: false,
                    aggregate: Aggregate::Average,
                    daily: daily(|day| ratio(day.voice_minutes, day.active_members)),
                    prev_daily: daily(|day| ratio(day.prev_voice_minutes, day.prev_active_members)),
                    hourly: Some(|point| ratio(point.voice_minutes, point.active_members)),
                    breakdown: None,
                    anomaly_key: None,
                    forecast: false,
                    tag: None,
                })
            }
            _ => None,
        })
        .collect()
}
