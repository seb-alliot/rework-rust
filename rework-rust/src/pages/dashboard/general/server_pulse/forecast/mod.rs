//! What the next days should look like, and the server's usual week and day.
mod habits;

use runique::prelude::*;

use super::{
    answer::{Anomaly, Growth, Predictions, TrendPoint},
    reasons::level_of,
};
use habits::{Habit, day_of, week_of};
use pages_core::dashboard::shared::{
    figures::{
        charts::{Chart, Kind, Plot, Series},
        measures::{Figure, MetricTab, PageTab},
    },
    page::page_links::link_to,
    writing::translated_texts::{about_minutes, decimal, percent, short_day, text, text_with},
};

const PERIODS: [&str; 5] = ["7", "14", "30", "60", "90"];

const USUAL_PERIOD: &str = "30";

/// Out of 100: under it, the page says not to rely on the forecast.
const FAIR_CONFIDENCE: f64 = 50.0;

/// The days of the small curves.
const RECENT: usize = 21;

const COUNTS: &str = "var(--series-2)";

#[derive(Serialize)]
pub struct Forecast {
    periods: Vec<PageTab>,
    /// `None` without enough days behind.
    content: Option<Content>,
}

#[derive(Serialize)]
struct Content {
    figures: Vec<Figure>,
    is_unsure: bool,
    metrics: Vec<MetricTab>,
    title: String,
    chart: Chart,
    week: Habit,
    day: Habit,
    habits_are_unsure: bool,
    anomalies: Vec<Unusual>,
}

/// A `callout`.
#[derive(Serialize)]
struct Unusual {
    level: &'static str,
    text: String,
}

/// The period of the address, or the usual one.
pub fn period_of(asked: Option<&str>) -> &'static str {
    PERIODS
        .into_iter()
        .find(|period| Some(*period) == asked)
        .unwrap_or(USUAL_PERIOD)
}

struct Trend {
    id: &'static str,
    label: &'static str,
    color: &'static str,
    of: fn(&Predictions) -> &[TrendPoint],
    written: fn(f64) -> String,
}

static TRENDS: [Trend; 3] = [
    Trend {
        id: "messages",
        label: "pulse_trend_messages",
        color: COUNTS,
        of: |predictions| &predictions.messages_trend,
        written: |value| decimal(value, 0),
    },
    Trend {
        id: "members",
        label: "pulse_trend_members",
        color: "var(--series-1)",
        of: |predictions| &predictions.members_trend,
        written: |value| decimal(value, 0),
    },
    Trend {
        id: "voice",
        label: "pulse_trend_voice",
        color: "var(--series-3)",
        of: |predictions| &predictions.voice_trend,
        written: about_minutes,
    },
];

impl Forecast {
    /// `series`: the curve the address asks for.
    pub fn of(
        predictions: Option<&Predictions>,
        guild_id: &str,
        period: &str,
        series: Option<&str>,
    ) -> Self {
        let shown = TRENDS
            .iter()
            .find(|trend| Some(trend.id) == series)
            .unwrap_or(&TRENDS[0]);
        let address = |period: &str, series: &str| {
            let page = link_to(guild_id, "/pulse/predictions");
            format!("{page}?days={period}&series={series}")
        };
        Self {
            periods: PERIODS
                .into_iter()
                .map(|choice| PageTab {
                    label: text_with("pulse_days_short", &[("n", choice)]),
                    icon: "",
                    href: address(choice, shown.id),
                    active: choice == period,
                })
                .collect(),
            content: predictions
                .filter(|predictions| predictions.has_data)
                .map(|predictions| Content {
                    figures: figures_of(predictions),
                    is_unsure: predictions.growth_forecast.confidence < FAIR_CONFIDENCE,
                    metrics: TRENDS
                        .iter()
                        .map(|trend| MetricTab {
                            href: address(period, trend.id),
                            active: trend.id == shown.id,
                            ..trend.tab(predictions)
                        })
                        .collect(),
                    title: text(shown.label),
                    chart: shown.chart((shown.of)(predictions)),
                    week: week_of(&predictions.seasonality),
                    day: day_of(&predictions.seasonality),
                    habits_are_unsure: predictions.seasonality.low_confidence,
                    anomalies: predictions.anomalies.iter().map(Unusual::of).collect(),
                }),
        }
    }
}

fn figures_of(predictions: &Predictions) -> Vec<Figure> {
    let Growth {
        predicted7d,
        predicted30d,
        confidence,
        daily_net,
    } = &predictions.growth_forecast;
    let sign = if *daily_net > 0.0 { "+" } else { "" };
    let observed = predictions.observed_days.to_string();
    vec![
        Figure::new("pulse_forecast_7d", decimal(*predicted7d, 0)),
        Figure::new("pulse_forecast_30d", decimal(*predicted30d, 0)),
        Figure::new(
            "pulse_forecast_per_day",
            format!("{sign}{}", decimal(*daily_net, 1)),
        ),
        Figure::new("pulse_forecast_confidence", percent(*confidence, 0))
            .hint(text_with("pulse_observed_days", &[("days", &observed)])),
    ]
}

impl Trend {
    fn tab(&self, predictions: &Predictions) -> MetricTab {
        let observed: Vec<f64> = (self.of)(predictions)
            .iter()
            .filter(|point| !point.predicted)
            .map(|point| point.value)
            .collect();
        MetricTab::new(
            text(self.label),
            observed
                .last()
                .map_or_else(|| "–".to_string(), |last| (self.written)(*last)),
            &observed[observed.len().saturating_sub(RECENT)..],
            self.color,
        )
    }

    fn chart(&self, points: &[TrendPoint]) -> Chart {
        // The projection starts from the last day seen, for the two curves to meet.
        let last_seen = points.iter().rposition(|point| !point.predicted);
        let projected = |read: fn(&TrendPoint) -> f64| -> Vec<Option<f64>> {
            points
                .iter()
                .enumerate()
                .map(|(at, point)| (point.predicted || Some(at) == last_seen).then(|| read(point)))
                .collect()
        };
        let mut series = vec![Series {
            label: text("pulse_legend_actual"),
            kind: Kind::Main,
            values: points
                .iter()
                .map(|point| (!point.predicted).then_some(point.value))
                .collect(),
        }];
        let is_projected = points.iter().any(|point| point.predicted);
        if is_projected {
            series.push(Series {
                label: text("pulse_legend_predicted"),
                kind: Kind::Projected,
                values: projected(|point| point.value),
            });
        }
        Plot {
            color: self.color,
            names: points
                .iter()
                .map(|point| short_day(&point.date_key))
                .collect(),
            series,
            range: is_projected.then(|| {
                [
                    projected(|point| point.lower.unwrap_or(point.value)),
                    projected(|point| point.upper.unwrap_or(point.value)),
                ]
            }),
            has_bars: false,
            written: &self.written,
        }
        .draw()
    }
}

impl Unusual {
    fn of(anomaly: &Anomaly) -> Self {
        let measure = match anomaly.metric.as_str() {
            "messages" => text("pulse_metric_name_messages"),
            "voice" => text("pulse_metric_name_voice"),
            "leaves" => text("pulse_metric_name_leaves"),
            other => other.to_string(),
        };
        let expected = (anomaly.expected_range.min + anomaly.expected_range.max) / 2.0;
        let name = if anomaly.kind == "spike" {
            "pulse_anomaly_spike"
        } else {
            "pulse_anomaly_drop"
        };
        Self {
            level: match level_of(&anomaly.severity) {
                "danger" => "danger",
                _ => "warning",
            },
            text: text_with(
                name,
                &[
                    ("metric", &measure),
                    ("date", &short_day(&anomaly.date_key)),
                    ("value", &decimal(anomaly.value, 0)),
                    ("expected", &decimal(expected, 0)),
                ],
            ),
        }
    }
}
