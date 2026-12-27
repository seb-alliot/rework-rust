//! The measures a card can draw, and those of the activity.
use runique::prelude::*;

use super::written_figures::{
    ratio, relative_delta, signed_number, written_minutes, written_number, written_ratio,
};
use crate::{
    answers::{Activity, Day, HourPoint},
    drawing::time_series::Aggregate,
};
use tools::writing::translated_texts::text;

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

impl Metric {
    /// A sum day by day, with nothing else said of it.
    pub fn plain(
        id: &'static str,
        label: &str,
        color: &'static str,
        format: fn(f64) -> String,
    ) -> Self {
        Self {
            id,
            label: text(label),
            short: None,
            hint: None,
            color,
            format,
            value: String::new(),
            delta: None,
            previous: None,
            invert: false,
            aggregate: Aggregate::Sum,
            daily: Vec::new(),
            prev_daily: Vec::new(),
            hourly: None,
            breakdown: None,
            anomaly_key: None,
            forecast: false,
            tag: None,
        }
    }

    /// Its value now and over the period before, in its own format.
    fn since(self, now: f64, before: f64) -> Self {
        Self {
            value: (self.format)(now),
            delta: relative_delta(now, before),
            previous: Some((self.format)(before)),
            ..self
        }
    }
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
    ids.iter()
        .filter_map(|id| match *id {
            "messages" => Some(messages(activity)),
            "active" => Some(active(activity)),
            "per-active" => Some(per_active(activity)),
            "net-joins" => Some(net_joins(activity)),
            "voice" if activity.voice_available => Some(voice(activity)),
            "voice-per-active" if activity.voice_available => Some(voice_per_active(activity)),
            _ => None,
        })
        .collect()
}

fn daily(activity: &Activity, read: fn(&Day) -> f64) -> Vec<f64> {
    activity.series.iter().map(read).collect()
}

fn messages(activity: &Activity) -> Metric {
    let count = &activity.kpis.messages;
    Metric {
        daily: daily(activity, |day| day.messages),
        prev_daily: daily(activity, |day| day.prev_messages),
        hourly: Some(|point| point.messages),
        breakdown: Some("messages"),
        anomaly_key: Some("messages"),
        forecast: true,
        ..Metric::plain("messages", "anx_metric_messages", SERIES[0], written_number)
            .since(count.value, count.previous)
    }
}

fn active(activity: &Activity) -> Metric {
    let count = &activity.kpis.active_members;
    Metric {
        short: Some(text("anx_short_active")),
        hint: Some(text("anx_metric_active_hint")),
        // Whole numbers for the period, averages on the curve.
        format: written_ratio,
        aggregate: Aggregate::Average,
        daily: daily(activity, |day| day.active_members),
        prev_daily: daily(activity, |day| day.prev_active_members),
        hourly: Some(|point| point.active_members),
        ..Metric::plain("active", "anx_metric_active", SERIES[6], written_number)
            .since(count.value, count.previous)
    }
}

fn per_active(activity: &Activity) -> Metric {
    let kpis = &activity.kpis;
    Metric {
        hint: Some(text("anx_metric_per_active_hint")),
        aggregate: Aggregate::Average,
        daily: daily(activity, |day| ratio(day.messages, day.active_members)),
        prev_daily: daily(activity, |day| {
            ratio(day.prev_messages, day.prev_active_members)
        }),
        hourly: Some(|point| ratio(point.messages, point.active_members)),
        ..Metric::plain(
            "per-active",
            "anx_metric_per_active",
            SERIES[4],
            written_ratio,
        )
        .since(
            ratio(kpis.messages.value, kpis.active_members.value),
            ratio(kpis.messages.previous, kpis.active_members.previous),
        )
    }
}

fn net_joins(activity: &Activity) -> Metric {
    let net = &activity.kpis.net_joins;
    Metric {
        short: Some(text("anx_short_net_joins")),
        hint: Some(text("anx_metric_net_joins_hint")),
        value: signed_number(net.value),
        delta: (net.previous > 0.0)
            .then(|| relative_delta(net.value, net.previous))
            .flatten(),
        previous: Some(signed_number(net.previous)),
        daily: daily(activity, |day| day.joined - day.left),
        prev_daily: daily(activity, |day| day.prev_joined - day.prev_left),
        ..Metric::plain(
            "net-joins",
            "anx_metric_net_joins",
            SERIES[3],
            written_number,
        )
    }
}

fn voice(activity: &Activity) -> Metric {
    let minutes = &activity.kpis.voice_minutes;
    Metric {
        short: Some(text("anx_short_voice")),
        daily: daily(activity, |day| day.voice_minutes),
        prev_daily: daily(activity, |day| day.prev_voice_minutes),
        hourly: Some(|point| point.voice_minutes),
        breakdown: Some("voice"),
        anomaly_key: Some("voiceMinutes"),
        forecast: true,
        ..Metric::plain("voice", "anx_metric_voice", SERIES[2], written_minutes)
            .since(minutes.value, minutes.previous)
    }
}

fn voice_per_active(activity: &Activity) -> Metric {
    let kpis = &activity.kpis;
    Metric {
        hint: Some(text("anx_metric_voice_per_active_hint")),
        aggregate: Aggregate::Average,
        daily: daily(activity, |day| ratio(day.voice_minutes, day.active_members)),
        prev_daily: daily(activity, |day| {
            ratio(day.prev_voice_minutes, day.prev_active_members)
        }),
        hourly: Some(|point| ratio(point.voice_minutes, point.active_members)),
        ..Metric::plain(
            "voice-per-active",
            "anx_metric_voice_per_active",
            SERIES[4],
            written_minutes,
        )
        .since(
            ratio(kpis.voice_minutes.value, kpis.active_members.value),
            ratio(kpis.voice_minutes.previous, kpis.active_members.previous),
        )
    }
}
