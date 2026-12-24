//! The segments side by side: their lines on one chart, their key figures.
use super::{
    Figure, Row,
    segments::{Kind, Segment},
};
use crate::{
    answers::Activity,
    drawing::chart_card::{SERIES, day_and_month, relative_delta, written_minutes, written_number},
};
use pages_core::dashboard::shared::{
    figures::charts::{Chart, Layer, lines},
    writing::translated_texts::{change_in, text, text_with},
};

/// A line a segment. The periods are laid day by day, not on the calendar.
pub(super) fn chart(segments: &[Segment], kind: Kind, metric: &str) -> Chart {
    let written: fn(f64) -> String = if metric == "voiceMinutes" {
        written_minutes
    } else {
        written_number
    };
    let length = segments
        .iter()
        .map(|segment| {
            segment
                .activity
                .as_ref()
                .map_or(0, |activity| activity.series.len())
        })
        .max()
        .unwrap_or_default();
    let names = if kind == Kind::Period {
        (1..=length)
            .map(|day| text_with("anx_cmp_day_n", &[("n", &day.to_string())]))
            .collect()
    } else {
        segments
            .first()
            .and_then(|segment| segment.activity.as_ref())
            .map(|activity| {
                activity
                    .series
                    .iter()
                    .map(|day| day_and_month(&day.date_key))
                    .collect()
            })
            .unwrap_or_default()
    };
    let layers = segments
        .iter()
        .enumerate()
        .map(|(at, segment)| Layer {
            label: segment.label.clone(),
            color: SERIES[at],
            values: segment
                .activity
                .as_ref()
                .map(|activity| {
                    activity
                        .series
                        .iter()
                        .map(|day| match metric {
                            "voiceMinutes" => day.voice_minutes,
                            "activeMembers" => day.active_members,
                            _ => day.messages,
                        })
                        .collect()
                })
                .unwrap_or_default(),
        })
        .collect();
    lines(names, layers, &written)
}

/// The key figures, and how far B is from A.
pub(super) fn rows(segments: &[Segment]) -> Vec<Row> {
    let value =
        |segment: &Segment, read: fn(&Activity) -> f64| segment.activity.as_ref().map_or(0.0, read);
    let figures: [Figure; 4] = [
        (
            "anx_metric_messages",
            |activity| activity.kpis.messages.value,
            written_number,
        ),
        (
            "anx_alert_m_active",
            |activity| activity.kpis.active_members.value,
            written_number,
        ),
        (
            "anx_metric_per_active",
            |activity| {
                let active = activity.kpis.active_members.value;
                if active > 0.0 {
                    (activity.kpis.messages.value / active * 10.0).round() / 10.0
                } else {
                    0.0
                }
            },
            written_number,
        ),
        (
            "anx_metric_voice",
            |activity| activity.kpis.voice_minutes.value,
            written_minutes,
        ),
    ];
    figures
        .iter()
        .map(|(label, read, shown)| {
            let values: Vec<f64> = segments
                .iter()
                .map(|segment| value(segment, *read))
                .collect();
            let a = values.first().copied().unwrap_or_default();
            let b = values.get(1).copied().unwrap_or_default();
            Row {
                label: text(label),
                values: values.iter().map(|value| shown(*value)).collect(),
                change: match relative_delta(b, a) {
                    Some(delta) => change_in(delta, "percent", "n"),
                    None => text("anx_delta_new"),
                },
            }
        })
        .collect()
}
