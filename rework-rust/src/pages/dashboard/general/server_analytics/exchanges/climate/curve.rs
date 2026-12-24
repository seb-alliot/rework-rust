//! The curve card: the share of toxic messages, their count, the average and
//! what was analysed.
use super::{
    ERROR,
    bot_answers::{Answer, Day},
    written_points, written_rate,
};
use crate::{
    answers::{Annotation, Anomaly},
    drawing::{
        chart_card::{Card, ChartCard, Metric, SERIES, relative_delta, written_number},
        time_series::Aggregate,
    },
    overview::Ask,
};
use pages_core::dashboard::shared::writing::translated_texts::text;

pub(super) fn curve_card(
    ask: &Ask<'_>,
    answer: &Answer,
    annotations: &[Annotation],
) -> Option<ChartCard> {
    let settings = ask.settings;
    let metrics = curve_metrics(answer);
    let no_anomalies: &[Anomaly] = &[];
    Card {
        settings,
        tab: "climate",
        metrics,
        dates: answer
            .daily
            .iter()
            .map(|day| day.date_key.clone())
            .collect(),
        hourly_possible: false,
        anomalies: no_anomalies,
        annotations,
        may_annotate: true,
        member_id: &ask.visit.member.session.user_id,
        may_delete_any: ask.may_delete_any,
        forecast_allowed: false,
        here: ask.here.clone(),
    }
    .draw(None, None)
}

fn curve_metrics(answer: &Answer) -> Vec<Metric> {
    let (now, before) = (&answer.current, &answer.previous);
    let pick = |days: &[Day], read: fn(&Day) -> f64| days.iter().map(read).collect::<Vec<f64>>();
    let both = |now: Option<f64>, before: Option<f64>| match (now, before) {
        (Some(now), Some(before)) => relative_delta(now, before),
        _ => None,
    };
    let metric =
        |id, label: &str, color, format: fn(f64) -> String, read: fn(&Day) -> f64| Metric {
            id,
            label: text(label),
            short: None,
            hint: None,
            color,
            format,
            value: String::new(),
            delta: None,
            previous: None,
            invert: true,
            aggregate: Aggregate::Sum,
            daily: pick(&answer.daily, read),
            prev_daily: pick(&answer.previous_daily, read),
            hourly: None,
            breakdown: None,
            anomaly_key: None,
            forecast: false,
            tag: None,
        };
    vec![
        Metric {
            hint: Some(text("aegis_metric_toxic_rate_hint")),
            value: now.toxic_rate.map_or_else(|| "—".to_string(), written_rate),
            delta: both(now.toxic_rate, before.toxic_rate),
            aggregate: Aggregate::Average,
            ..metric(
                "toxicRate",
                "aegis_metric_toxic_rate",
                ERROR,
                written_rate,
                |day| day.toxic_rate.unwrap_or_default(),
            )
        },
        Metric {
            value: written_number(now.toxic),
            delta: relative_delta(now.toxic, before.toxic),
            ..metric(
                "toxic",
                "aegis_metric_toxic",
                ERROR,
                written_number,
                |day| day.toxic,
            )
        },
        Metric {
            value: now.avg_toxicity.map_or_else(
                || "—".to_string(),
                |average| format!("{} / 100", written_points(average)),
            ),
            delta: both(now.avg_toxicity, before.avg_toxicity),
            aggregate: Aggregate::Average,
            ..metric(
                "avgToxicity",
                "aegis_metric_avg",
                SERIES[3],
                written_points,
                |day| day.avg_toxicity.unwrap_or_default(),
            )
        },
        Metric {
            value: written_number(now.analyzed),
            delta: relative_delta(now.analyzed, before.analyzed),
            invert: false,
            ..metric(
                "analyzed",
                "aegis_metric_analyzed",
                SERIES[0],
                written_number,
                |day| day.analyzed,
            )
        },
    ]
}
