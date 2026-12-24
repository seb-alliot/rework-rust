//! The health of the bot over time.
use runique::prelude::*;

use super::PATH;
use crate::{
    layout::figures::ZONE,
    overview::answers::{Health, Sample, Stats},
};
use pages_core::dashboard::shared::{
    figures::{
        charts::{self, Chart, Layer},
        measures::PageTab,
    },
    page::page_links::query_of,
    writing::translated_texts::{number, text, text_with},
};

/// How many colors the plans share.
pub(super) const SHADES: usize = 5;

const MEGABYTE: f64 = 1024.0 * 1024.0;

/// Over how many minutes the health is drawn, and what it is called.
pub(super) const WINDOWS: [(&str, &str); 3] = [
    ("60", "cns_window_hour"),
    ("360", "cns_window_six_hours"),
    ("1440", "cns_window_day"),
];

pub(super) const MEASURES: [(&str, &str); 3] = [
    ("memory", "cns_measure_memory"),
    ("ping", "cns_measure_ping"),
    ("reach", "cns_measure_reach"),
];

#[derive(Serialize)]
pub(super) struct HealthCard {
    description: String,
    measures: Vec<PageTab>,
    windows: Vec<PageTab>,
    /// When each value was taken, in milliseconds: the script writes them at the
    /// hour of the browser.
    instants: Vec<i64>,
    /// One for each measure.
    panels: Vec<Panel>,
}

#[derive(Serialize)]
struct Panel {
    name: &'static str,
    is_shown: bool,
    chart: Option<Chart>,
}

impl HealthCard {
    pub(super) fn of(
        stats: Option<&Stats>,
        health: Option<&Health>,
        window: &'static str,
        metric: &'static str,
    ) -> Self {
        let tab = |label: &str, window: &str, metric: &str, active: bool| PageTab {
            label: text(label),
            icon: "",
            href: format!(
                "{PATH}{}",
                query_of(&[("window", window), ("metric", metric)])
            ),
            active,
        };
        let samples = health
            .map(|health| health.samples.as_slice())
            // A single value draws nothing.
            .filter(|samples| samples.len() > 1);
        Self {
            description: stats
                .map(|stats| text_with("cns_uptime", &[("time", &uptime(stats.uptime))]))
                .unwrap_or_default(),
            measures: MEASURES
                .iter()
                .map(|(name, label)| tab(label, window, name, *name == metric))
                .collect(),
            windows: WINDOWS
                .iter()
                .map(|(name, label)| tab(label, name, metric, *name == window))
                .collect(),
            instants: samples
                .unwrap_or_default()
                .iter()
                .map(|sample| sample.t)
                .collect(),
            panels: MEASURES
                .iter()
                .map(|(name, _)| Panel {
                    name,
                    is_shown: *name == metric,
                    chart: samples.map(|samples| curves(name, samples)),
                })
                .collect(),
        }
    }
}

fn curves(metric: &str, samples: &[Sample]) -> Chart {
    let layer = |label: &str, color: &'static str, of: fn(&Sample) -> f64| Layer {
        label: text(label),
        color,
        values: samples.iter().map(of).collect(),
    };
    let names = samples.iter().map(|sample| hour(sample.t)).collect();
    let whole = |value: f64| number(value.round() as i64);
    match metric {
        "memory" => charts::lines(
            names,
            vec![
                layer("cns_curve_heap", "var(--primary-color)", |sample| {
                    sample.heap_used / MEGABYTE
                }),
                layer("cns_curve_rss", "#a855f7", |sample| sample.rss / MEGABYTE),
            ],
            &|value| text_with("cns_megabytes", &[("n", &whole(value))]),
        ),
        "ping" => charts::lines(
            names,
            vec![
                layer("cns_curve_ping", "#0ea5e9", |sample| sample.average_ping),
                layer("cns_curve_cpu", "#f59e0b", |sample| sample.cpu),
            ],
            &whole,
        ),
        _ => charts::lines(
            names,
            vec![
                layer("cns_space_servers", "#10b981", |sample| sample.guilds),
                layer("cns_curve_shards", "#ef4444", |sample| sample.online_shards),
            ],
            &whole,
        ),
    }
}

/// `18:30`.
fn hour(milliseconds: i64) -> String {
    DateTime::from_timestamp_millis(milliseconds)
        .map(|date| date.with_timezone(&ZONE).format("%H:%M").to_string())
        .unwrap_or_default()
}

/// `3 j 4 h`, `4 h 12 min` or `12 min`.
pub(crate) fn uptime(seconds: i64) -> String {
    let (days, hours, minutes) = (
        seconds / 86_400,
        seconds % 86_400 / 3600,
        seconds % 3600 / 60,
    );
    let written = |name: &str, value: i64| text_with(name, &[("n", &number(value))]);
    if days > 0 {
        format!(
            "{} {}",
            written("age_days", days),
            written("age_hours", hours)
        )
    } else if hours > 0 {
        format!(
            "{} {}",
            written("age_hours", hours),
            written("age_minutes", minutes)
        )
    } else {
        written("age_minutes", minutes)
    }
}
