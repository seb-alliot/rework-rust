//! The curve of a member on their sheet and in their file: the card of
//! Analytics itself, over days the page already has, as `FicheChart.svelte`.
use crate::{
    drawing::{
        chart_card::{Card, Metric, SERIES, relative_delta, written_minutes, written_number},
        time_series::Aggregate,
    },
    tools::filters::Settings,
};
use pages_core::dashboard::shared::writing::translated_texts::text;

pub use crate::{drawing::chart_card::ChartCard, tools::filters::Asked};

/// The messages and the minutes in voice of a member, day by day.
pub struct Days {
    /// `2026-12-21`, along the values.
    pub dates: Vec<String>,
    pub messages: Vec<f64>,
    pub voice: Vec<f64>,
    /// The messages and the voice of as many days before, when they are known.
    pub before: Option<(Vec<f64>, Vec<f64>)>,
}

/// Where the card is: its address, what it says beside the curve, and the
/// names of the two measures.
pub struct Shown<'a> {
    pub address: &'a str,
    pub kept: Vec<(&'static str, String)>,
    pub messages: &'a str,
    pub voice: &'a str,
}

/// `None` when nothing was recorded.
pub fn curve(asked: Asked, days: Days, shown: Shown<'_>) -> Option<ChartCard> {
    if !days
        .messages
        .iter()
        .chain(&days.voice)
        .any(|value| *value > 0.0)
    {
        return None;
    }
    let settings = Settings::elsewhere(
        asked,
        shown.address,
        shown.kept,
        days.dates.len().max(1) as u32,
    );
    let (messages_before, voice_before) = days.before.unzip();
    let metrics = vec![
        measure(
            "messages",
            shown.messages,
            SERIES[0],
            written_number,
            days.messages,
            messages_before,
        ),
        measure(
            "voice",
            shown.voice,
            SERIES[2],
            written_minutes,
            days.voice,
            voice_before,
        ),
    ];
    Card {
        settings: &settings,
        tab: "",
        metrics,
        dates: days.dates,
        hourly_possible: false,
        anomalies: &[],
        annotations: &[],
        may_annotate: false,
        member_id: "",
        may_delete_any: false,
        forecast_allowed: true,
        here: String::new(),
    }
    .draw(None, None)
}

fn measure(
    id: &'static str,
    label: &str,
    color: &'static str,
    format: fn(f64) -> String,
    daily: Vec<f64>,
    before: Option<Vec<f64>>,
) -> Metric {
    let total: f64 = daily.iter().sum();
    let total_before = before.as_ref().map(|days| days.iter().sum::<f64>());
    Metric {
        id,
        label: text(label),
        short: None,
        hint: None,
        color,
        format,
        value: format(total),
        delta: total_before.and_then(|before| relative_delta(total, before)),
        previous: None,
        invert: false,
        aggregate: Aggregate::Sum,
        daily,
        prev_daily: before.unwrap_or_default(),
        hourly: None,
        breakdown: None,
        anomaly_key: None,
        forecast: true,
        tag: None,
    }
}
