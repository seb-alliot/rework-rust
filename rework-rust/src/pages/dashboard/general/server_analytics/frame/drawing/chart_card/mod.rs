//! The card of a curve: the figures on top pick the measure, the toolbar sets
//! the step (hour, day, week, month), the drawing (curve, bars, stacked by
//! channel or category, table) and the layers (smoothed, period before,
//! forecast). Under it, the figures of the period and the marks: the notes of
//! the team and the unusual days. Drawn by `components/analytics/chart_card.html`.
mod curve;
mod day_labels;
mod facts;
mod metrics;
mod needs;
mod stack;
mod toolbar;
mod written_figures;

use runique::prelude::*;

use super::time_series::{Aggregate, FORECAST_LEAST_DAYS, Step, aggregate, bucket_days, forecast};
use crate::{
    answers::{Annotation, Anomaly, Breakdown, Hourly},
    filters::{ChartView, Settings},
};
use day_labels::{bucket_label, hour_label};
use facts::{Fact, Marker, facts};
use stack::Stack;
use toolbar::{Hero, Tile, Toggle, ViewButton};
use tools::{
    figures::charts::Chart,
    writing::translated_texts::{text, text_with},
};

pub use day_labels::day_and_month;
pub use metrics::{Metric, SERIES, SERIES_NEUTRAL, ServerTag, activity_metrics};
pub use needs::Needs;
pub use written_figures::{relative_delta, written_minutes, written_number, written_ratio};

/// The days foreseen after the period.
const FORECAST_DAYS: usize = 7;

/// What the card is made of, before what it reads on demand.
pub struct Card<'a> {
    pub settings: &'a Settings,
    /// The view the card is in, its links staying there.
    pub tab: &'a str,
    pub metrics: Vec<Metric>,
    /// The days of the period, along `daily`.
    pub dates: Vec<String>,
    /// A step of an hour may exist: a short period, no filter of scope.
    pub hourly_possible: bool,
    pub anomalies: &'a [Anomaly],
    pub annotations: &'a [Annotation],
    /// The member writes notes; deletes theirs, or any as a manager.
    pub may_annotate: bool,
    pub member_id: &'a str,
    pub may_delete_any: bool,
    /// The period ends today: a forecast means something.
    pub forecast_allowed: bool,
    /// The address of the page, under which the notes are written.
    pub here: String,
}

/// The days shown, gathered by the step.
struct Shaped {
    keys: Vec<String>,
    labels: Vec<String>,
    values: Vec<f64>,
    previous: Vec<f64>,
    /// The slot of each day.
    day_slots: Vec<(String, usize)>,
}

#[derive(Serialize)]
pub struct ChartCard {
    tiles: Vec<Tile>,
    hero: Hero,
    steps: Vec<Toggle>,
    views: Vec<ViewButton>,
    smooth: Toggle,
    previous: Toggle,
    forecast: Option<Toggle>,
    note: Option<NoteForm>,
    hour_fallback: bool,
    table: Option<Table>,
    stack: Option<Stack>,
    chart: Option<Chart>,
    facts: Vec<Fact>,
    outlook: Option<String>,
    markers: Vec<Marker>,
}

#[derive(Serialize)]
struct NoteForm {
    min: String,
    max: String,
    date: String,
}

#[derive(Serialize)]
struct Table {
    head: String,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    label: String,
    value: String,
    previous: String,
}

impl Card<'_> {
    fn metric(&self) -> Option<&Metric> {
        let asked = self.settings.metric.as_deref();
        self.metrics
            .iter()
            .find(|metric| Some(metric.id) == asked)
            .or_else(|| self.metrics.first())
    }

    fn is_stacked(&self) -> bool {
        self.settings.chart_view.is_stacked()
            && self
                .metric()
                .is_some_and(|metric| metric.breakdown.is_some())
    }

    fn href(&self, changes: &[(&'static str, Option<String>)]) -> String {
        self.settings.href(self.tab, changes)
    }

    pub fn draw(self, hourly: Option<Hourly>, breakdown: Option<Breakdown>) -> Option<ChartCard> {
        let metric = self.metric()?;
        let settings = self.settings;
        let days = settings.days();
        let stacked = self.is_stacked();
        let hourly = hourly.filter(|hourly| hourly.available && !hourly.points.is_empty());
        let step = if stacked {
            match settings.step {
                Step::Week | Step::Month => settings.step,
                _ => Step::Day,
            }
        } else {
            settings.step.resolved(days, hourly.is_some())
        };
        let shaped = self.shape(metric, step, hourly.as_ref());
        let can_forecast = self.forecast_allowed
            && metric.forecast
            && step == Step::Day
            && self.dates.len() >= FORECAST_LEAST_DAYS
            && !stacked;
        let projection = (settings.forecast && can_forecast)
            .then(|| forecast(&metric.daily, &self.dates, FORECAST_DAYS))
            .flatten();
        let compare = settings.compare;
        let format = metric.format;

        let chart = (!stacked && settings.chart_view != ChartView::Table)
            .then(|| self.curve(metric, &shaped, projection.as_ref(), step));

        let stack = stacked.then(|| Stack::of(breakdown, step, settings.chart_view, format));
        let table = (settings.chart_view == ChartView::Table).then(|| Table::of(metric, &shaped));
        let outlook = (settings.forecast && can_forecast && metric.aggregate == Aggregate::Sum)
            .then(|| self.month_outlook(metric))
            .flatten()
            .map(|value| text_with("anx_forecast_month", &[("value", &format(value.round()))]));

        Some(ChartCard {
            tiles: self.tiles(metric),
            hero: self.hero(metric),
            steps: self.steps(stacked),
            views: self.views(metric),
            smooth: self.switch("anx_opt_smooth", "smooth", settings.smooth, stacked),
            previous: Toggle {
                label: text("anx_opt_previous"),
                href: self.href(&[("compare", compare.then(|| "0".to_string()))]),
                active: compare,
                disabled: stacked,
                title: String::new(),
            },
            forecast: metric.forecast.then(|| Toggle {
                active: settings.forecast && can_forecast,
                title: if can_forecast {
                    String::new()
                } else {
                    text("anx_forecast_unavailable")
                },
                ..self.switch(
                    "anx_opt_forecast",
                    "forecast",
                    settings.forecast,
                    !can_forecast,
                )
            }),
            note: self.may_annotate.then(|| NoteForm {
                min: self.dates.first().cloned().unwrap_or_default(),
                max: self.dates.last().cloned().unwrap_or_default(),
                date: self.dates.last().cloned().unwrap_or_default(),
            }),
            hour_fallback: settings.step == Step::Hour && self.needs().hourly && hourly.is_none(),
            facts: facts(metric, &shaped, step),
            outlook,
            markers: if stacked {
                Vec::new()
            } else {
                self.markers(metric)
            },
            table,
            stack,
            chart,
        })
    }

    /// Turns `key` on in the address, or off once it is.
    fn switch(&self, label: &str, key: &'static str, is_on: bool, disabled: bool) -> Toggle {
        Toggle {
            label: text(label),
            href: self.href(&[(key, (!is_on).then(|| "1".to_string()))]),
            active: is_on,
            disabled,
            title: String::new(),
        }
    }

    fn shape(&self, metric: &Metric, step: Step, hourly: Option<&Hourly>) -> Shaped {
        if step == Step::Hour
            && let (Some(hourly), Some(read)) = (hourly, metric.hourly)
        {
            let days = self.settings.days();
            return Shaped {
                keys: hourly
                    .points
                    .iter()
                    .map(|point| point.key.clone())
                    .collect(),
                labels: hourly
                    .points
                    .iter()
                    .map(|point| hour_label(&point.key, days))
                    .collect(),
                values: hourly.points.iter().map(read).collect(),
                previous: hourly.prev.iter().map(read).collect(),
                day_slots: hourly
                    .points
                    .iter()
                    .enumerate()
                    .map(|(at, point)| (point.key.get(..10).unwrap_or_default().to_string(), at))
                    .collect(),
            };
        }
        let step = if step == Step::Hour { Step::Day } else { step };
        let buckets = bucket_days(&self.dates, step);
        let mut day_slots = Vec::new();
        for (slot, bucket) in buckets.iter().enumerate() {
            for at in &bucket.indices {
                day_slots.push((self.dates[*at].clone(), slot));
            }
        }
        Shaped {
            keys: buckets.iter().map(|bucket| bucket.key.clone()).collect(),
            labels: buckets
                .iter()
                .map(|bucket| bucket_label(&bucket.key, step))
                .collect(),
            values: aggregate(&metric.daily, &buckets, metric.aggregate),
            previous: aggregate(&metric.prev_daily, &buckets, metric.aggregate),
            day_slots,
        }
    }
}

impl Table {
    fn of(metric: &Metric, shaped: &Shaped) -> Self {
        let written = |value: Option<&f64>| (metric.format)(value.copied().unwrap_or_default());
        let rows = shaped.labels.iter().zip(&shaped.values).enumerate();
        Self {
            head: metric.label.clone(),
            rows: rows
                .map(|(at, (label, value))| Row {
                    label: label.clone(),
                    value: written(Some(value)),
                    previous: written(shaped.previous.get(at)),
                })
                .collect(),
        }
    }
}

impl Shaped {
    fn slot_of(&self, date_key: &str) -> Option<usize> {
        self.day_slots
            .iter()
            .find(|(day, _)| day == date_key)
            .map(|(_, slot)| *slot)
            .filter(|slot| *slot < self.keys.len())
    }
}
