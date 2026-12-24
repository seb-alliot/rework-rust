//! How the score moved.
use runique::prelude::*;

use super::{
    DAYS_PER_WEEK, day_of,
    day_score::{Measure, measures},
    figures_of,
};
use crate::{
    answer::{Alert, Point},
    reasons::alert_text,
};
use pages_core::dashboard::shared::{
    figures::{
        charts::{Chart, Kind, Plot, Series, moving_average},
        measures::{Change, Figure, MetricTab},
    },
    page::page_links::link_to,
    writing::translated_texts::{decimal, short_day, text},
};

/// The days of the small curves.
const RECENT: usize = 14;

/// From this many days on, the curve comes with its average.
const ENOUGH_TO_SMOOTH: usize = 10;

#[derive(Serialize)]
pub(super) struct History {
    pub(super) metrics: Vec<MetricTab>,
    chart: Chart,
    day: Day,
}

#[derive(Serialize)]
struct Day {
    title: String,
    scores: String,
    figures: Vec<Figure>,
    alerts: Vec<String>,
}

impl History {
    pub(super) fn of(
        points: &[Point],
        guild_id: &str,
        metric: Option<&str>,
        day: Option<&str>,
    ) -> Self {
        let measures = measures();
        let last = points.len() - 1;
        let shown = measures
            .iter()
            .find(|measure| Some(measure.id) == metric)
            .unwrap_or(&measures[0]);
        let picked = points
            .iter()
            .position(|point| Some(point.date_key.as_str()) == day)
            .unwrap_or(last);
        let address = |metric: &str, day: &str| {
            let page = link_to(guild_id, "/pulse");
            format!("{page}?metric={metric}&day={day}#history")
        };
        let picked_day = &points[picked].date_key;
        let mut chart = curve_of(points, shown);
        for ((at, slot), point) in chart.slots.iter_mut().enumerate().zip(points) {
            slot.href = Some(address(shown.id, &point.date_key));
            slot.is_picked = at == picked && picked != last;
        }
        for (at, point) in points.iter().enumerate() {
            let alert = |wanted: &dyn Fn(&Alert) -> bool| {
                point
                    .alerts()
                    .iter()
                    .find(|alert| wanted(alert))
                    .map(alert_text)
            };
            if let Some(said) = alert(&|alert| alert.severity == "danger") {
                chart.mark(at, "down", said);
            } else if let Some(said) = alert(&|alert| alert.code.as_deref() == Some("excellent")) {
                chart.mark(at, "up", said);
            }
        }
        Self {
            metrics: measures
                .iter()
                .map(|measure| {
                    let values: Vec<f64> = points
                        .iter()
                        .map(|point| (measure.of)(&point.scores))
                        .collect();
                    let recent = &values[values.len().saturating_sub(RECENT)..];
                    let week_ago = last.checked_sub(DAYS_PER_WEEK).map(|at| values[at]);
                    MetricTab {
                        change: week_ago.map(|before| Change::points(values[last] - before)),
                        href: address(measure.id, picked_day),
                        active: measure.id == shown.id,
                        ..MetricTab::new(
                            measure.label.clone(),
                            decimal(values[last], 0),
                            recent,
                            measure.color,
                        )
                    }
                })
                .collect(),
            chart,
            day: Day {
                title: day_of(picked_day),
                scores: measures
                    .iter()
                    .map(|measure| {
                        let score = decimal((measure.of)(&points[picked].scores), 0);
                        format!("{} {score}", measure.label)
                    })
                    .collect::<Vec<_>>()
                    .join(" · "),
                figures: figures_of(
                    &points[picked].metrics,
                    picked.checked_sub(1).map(|at| &points[at].metrics),
                    false,
                ),
                // Those of the last day are in the advice.
                alerts: if picked == last {
                    Vec::new()
                } else {
                    points[picked].alerts().iter().map(alert_text).collect()
                },
            },
        }
    }
}

fn curve_of(points: &[Point], measure: &Measure) -> Chart {
    let values: Vec<f64> = points
        .iter()
        .map(|point| (measure.of)(&point.scores))
        .collect();
    let is_smoothed = values.len() >= ENOUGH_TO_SMOOTH;
    let mut series = vec![Series {
        label: measure.label.clone(),
        kind: if is_smoothed { Kind::Faded } else { Kind::Main },
        values: values.iter().copied().map(Some).collect(),
    }];
    if is_smoothed {
        series.push(Series {
            label: text("pulse_smoothed"),
            kind: Kind::Main,
            values: moving_average(&values, DAYS_PER_WEEK),
        });
    }
    Plot {
        color: measure.color,
        names: points
            .iter()
            .map(|point| short_day(&point.date_key))
            .collect(),
        series,
        range: None,
        has_bars: false,
        written: &|value| decimal(value, 0),
    }
    .draw()
}
