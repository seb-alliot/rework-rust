//! What happens in the category day by day: its messages, its voice and its active
//! members, these split by what they did.
use super::answer::{ActiveDay, Answer, Compared, Day};
use crate::{
    drawing::{
        chart_card::{
            Card, ChartCard, Metric, SERIES, day_and_month, relative_delta, written_minutes,
            written_number,
        },
        time_series::Aggregate,
    },
    tools::filters::Settings,
};
use pages_core::dashboard::shared::{
    figures::charts::{Chart, Layer, stacked},
    writing::translated_texts::text,
};

/// The measure whose split is shown under the curve.
const MEMBERS: &str = "members";

/// `settings`: those of the sheet, at its address.
pub fn curve(answer: &Answer, settings: &Settings) -> Option<ChartCard> {
    let (now, before) = (&answer.series.current, &answer.series.previous);
    let read = |days: &[Day], value: fn(&Day) -> f64| days.iter().map(value).collect::<Vec<f64>>();
    let messages: fn(&Day) -> f64 = |day| day.messages;
    let voice: fn(&Day) -> f64 = |day| day.voice_minutes;
    let figures = &answer.kpis;
    let members = Metric {
        value: written_number(figures.active_members),
        hint: Some(text("anx_category_active_hint")),
        aggregate: Aggregate::Average,
        ..metric(
            MEMBERS,
            "anx_kpi_active_members",
            SERIES[2],
            written_number,
            &Compared::default(),
            answer.daily.iter().map(ActiveDay::everyone).collect(),
            Vec::new(),
        )
    };
    Card {
        settings,
        tab: "",
        metrics: vec![
            metric(
                "messages",
                "anx_kpi_messages",
                SERIES[0],
                written_number,
                &figures.messages,
                read(now, messages),
                read(before, messages),
            ),
            metric(
                "voice",
                "anx_kpi_voice",
                SERIES[1],
                written_minutes,
                &figures.voice_minutes,
                read(now, voice),
                read(before, voice),
            ),
            members,
        ],
        dates: now.iter().map(|day| day.date_key.clone()).collect(),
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

fn metric(
    id: &'static str,
    label: &str,
    color: &'static str,
    format: fn(f64) -> String,
    figure: &Compared,
    daily: Vec<f64>,
    prev_daily: Vec<f64>,
) -> Metric {
    Metric {
        id,
        label: text(label),
        short: None,
        hint: None,
        color,
        format,
        value: format(figure.value),
        delta: figure
            .previous
            .and_then(|previous| relative_delta(figure.value, previous)),
        previous: None,
        invert: false,
        aggregate: Aggregate::Sum,
        daily,
        prev_daily,
        hourly: None,
        breakdown: None,
        anomaly_key: None,
        forecast: true,
        tag: None,
    }
}

/// Who writes, who speaks and who does both, under the curve of the members alone.
pub fn members_split(answer: &Answer, settings: &Settings) -> Option<Chart> {
    if settings.metric.as_deref() != Some(MEMBERS) {
        return None;
    }
    let layer = |label: &str, color: &'static str, value: fn(&ActiveDay) -> f64| Layer {
        label: text(label),
        color,
        values: answer.daily.iter().map(value).collect(),
    };
    let days = answer.series.current.iter();
    Some(stacked(
        days.map(|day| day_and_month(&day.date_key)).collect(),
        vec![
            layer("anx_category_text_only", SERIES[0], |day| day.text_only),
            layer("anx_category_voice_only", SERIES[1], |day| day.voice_only),
            layer("anx_category_both", SERIES[2], |day| day.both),
        ],
        &written_number,
    ))
}
