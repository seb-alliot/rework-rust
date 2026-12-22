//! The card of a curve: the figures on top pick the measure, the toolbar sets
//! the step (hour, day, week, month), the drawing (curve, bars, stacked by
//! channel or category, table) and the layers (smoothed, period before,
//! forecast). Under it, the figures of the period and the marks: the notes of
//! the team and the unusual days. Drawn by `components/analytics/chart_card.html`.
use runique::{prelude::*, translation::current_lang};

use super::{
    answers::{Activity, Annotation, Anomaly, Breakdown, HourPoint, Hourly},
    filters::{ChartView, Settings},
    time_series::{
        Aggregate, FORECAST_LEAST_DAYS, Step, aggregate, bucket_days, days_left_in_month, forecast,
        moving_average, trend_percent,
    },
};
use crate::pages::dashboard::shared::{
    charts::{Chart, Kind, Layer, Plot, Series, stacked},
    translated_texts::{about_minutes, change_in, decimal, short_day, text, text_with},
};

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
/// The days foreseen after the period.
const FORECAST_DAYS: usize = 7;
/// Under it, a change is none.
const SMALLEST_CHANGE: f64 = 0.05;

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

/// As a number is written in Analytics: `1 234,5`.
pub fn written_number(value: f64) -> String {
    decimal(value, 3)
}

pub fn written_ratio(value: f64) -> String {
    decimal((value * 10.0).round() / 10.0, 1)
}

pub fn written_minutes(value: f64) -> String {
    about_minutes(value)
}

/// `(value - previous) / previous` in percent; `None` when it started from nothing.
pub fn relative_delta(value: f64, previous: f64) -> Option<f64> {
    if previous == 0.0 {
        return (value == 0.0).then_some(0.0);
    }
    Some((value - previous) / previous * 100.0)
}

fn ratio(part: f64, whole: f64) -> f64 {
    if whole > 0.0 {
        (part / whole * 10.0).round() / 10.0
    } else {
        0.0
    }
}

fn signed_number(value: f64) -> String {
    let sign = if value > 0.0 { "+" } else { "" };
    format!("{sign}{}", written_number(value))
}

/// The measures of `/analytics/activity` asked by `ids`, in that order.
pub fn activity_metrics(activity: &Activity, ids: &[&str]) -> Vec<Metric> {
    let kpis = &activity.kpis;
    let series = &activity.series;
    let daily = |read: fn(&super::answers::Day) -> f64| series.iter().map(read).collect::<Vec<_>>();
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
    /// Where the notes are written.
    pub api: String,
}

/// What the card reads only when asked for it.
pub struct Needs {
    pub hourly: bool,
    /// `messages` or `voice`, and `channel` or `category`.
    pub breakdown: Option<(&'static str, &'static str)>,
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

/// A figure on top, which picks the measure.
#[derive(Serialize)]
struct Tile {
    label: String,
    short: String,
    value: String,
    hint: String,
    /// The value of the period before, when it is compared.
    previous: Option<String>,
    color: &'static str,
    href: String,
    active: bool,
    tag: Option<ServerTag>,
}

/// The big figure a phone shows.
#[derive(Serialize)]
struct Hero {
    value: String,
    label: String,
    delta: Option<String>,
    /// `success`, `error` or empty.
    tone: &'static str,
    previous: Option<String>,
    before: Option<String>,
    after: Option<String>,
}

#[derive(Serialize)]
struct Toggle {
    label: String,
    href: String,
    active: bool,
    disabled: bool,
    title: String,
}

#[derive(Serialize)]
struct ViewButton {
    label: String,
    icon: &'static str,
    href: String,
    active: bool,
    disabled: bool,
    is_wide_only: bool,
}

#[derive(Serialize)]
struct NoteForm {
    writes: String,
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

#[derive(Serialize)]
struct Stack {
    is_unavailable: bool,
    is_empty: bool,
    chart: Option<Chart>,
}

#[derive(Serialize)]
struct Fact {
    label: String,
    value: String,
    sub: String,
    tone: &'static str,
    title: String,
}

#[derive(Serialize)]
struct Marker {
    is_note: bool,
    icon: &'static str,
    date: String,
    text: String,
    author: Option<String>,
    /// How to take the note away, when the member may.
    deletes: Option<String>,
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

    pub fn needs(&self) -> Needs {
        let stacked = self.is_stacked();
        let days = self.settings.days();
        Needs {
            hourly: !stacked
                && self.hourly_possible
                && self.settings.step.resolved(days, true) == Step::Hour,
            breakdown: self
                .metric()
                .and_then(|metric| metric.breakdown)
                .filter(|_| stacked)
                .map(|kind| {
                    let dimension = if self.settings.chart_view == ChartView::StackCategory {
                        "category"
                    } else {
                        "channel"
                    };
                    (kind, dimension)
                }),
        }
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

        let chart = (!stacked && settings.chart_view != ChartView::Table).then(|| {
            let extra = projection
                .as_ref()
                .map_or(0, |projection| projection.values.len());
            let padded = |values: &[f64]| -> Vec<Option<f64>> {
                values
                    .iter()
                    .map(|value| Some(*value))
                    .chain(std::iter::repeat_n(None, extra))
                    .collect()
            };
            let mut names = shaped.labels.clone();
            let mut series = vec![Series {
                label: metric.label.clone(),
                kind: Kind::Main,
                values: padded(&shaped.values),
            }];
            if compare {
                series.push(Series {
                    label: text("anx_trend_previous"),
                    kind: Kind::Previous,
                    values: padded(&shaped.previous),
                });
            }
            if settings.smooth {
                let mut smoothed = moving_average(&shaped.values, step.smoothing_window());
                smoothed.extend(std::iter::repeat_n(None, extra));
                series.push(Series {
                    label: text("anx_series_smoothed"),
                    kind: Kind::Faded,
                    values: smoothed,
                });
            }
            let mut range = None;
            if let Some(projection) = &projection {
                names.extend(projection.dates.iter().map(|date| short_day(date)));
                let last = shaped.values.last().copied().unwrap_or_default();
                let lead = shaped.values.len().saturating_sub(1);
                let projected = |values: &[f64]| -> Vec<Option<f64>> {
                    std::iter::repeat_n(None, lead)
                        .chain(std::iter::once(Some(last)))
                        .chain(values.iter().map(|value| Some(*value)))
                        .collect()
                };
                series.push(Series {
                    label: text("anx_series_forecast"),
                    kind: Kind::Projected,
                    values: projected(&projection.values),
                });
                range = Some([projected(&projection.low), projected(&projection.high)]);
            }
            let mut chart = Plot {
                color: metric.color,
                names,
                series,
                range,
                has_bars: settings.chart_view == ChartView::Bar,
                written: &format,
            }
            .draw();
            for note in self.annotations {
                if let Some(at) = shaped.slot_of(&note.date_key) {
                    chart.mark(
                        at,
                        "note",
                        text_with("anx_note_marker", &[("label", &note.label)]),
                    );
                }
            }
            for anomaly in self.visible_anomalies(metric) {
                if let Some(at) = shaped.slot_of(&anomaly.date_key) {
                    let tone = if anomaly.direction == "up" {
                        "up"
                    } else {
                        "down"
                    };
                    chart.mark(at, tone, anomaly_text(anomaly, metric));
                }
            }
            chart
        });

        let stack = stacked.then(|| Stack::of(breakdown, step, settings.chart_view, format));
        let table = (settings.chart_view == ChartView::Table).then(|| Table {
            head: metric.label.clone(),
            rows: (0..shaped.labels.len())
                .map(|at| Row {
                    label: shaped.labels[at].clone(),
                    value: format(shaped.values[at]),
                    previous: format(shaped.previous.get(at).copied().unwrap_or_default()),
                })
                .collect(),
        });
        let outlook = (settings.forecast && can_forecast && metric.aggregate == Aggregate::Sum)
            .then(|| self.month_outlook(metric))
            .flatten()
            .map(|value| text_with("anx_forecast_month", &[("value", &format(value.round()))]));

        Some(ChartCard {
            tiles: self.tiles(metric),
            hero: self.hero(metric),
            steps: self.steps(stacked),
            views: self.views(metric),
            smooth: Toggle {
                label: text("anx_opt_smooth"),
                href: self.href(&[("smooth", (!settings.smooth).then(|| "1".to_string()))]),
                active: settings.smooth,
                disabled: stacked,
                title: String::new(),
            },
            previous: Toggle {
                label: text("anx_opt_previous"),
                href: self.href(&[("compare", compare.then(|| "0".to_string()))]),
                active: compare,
                disabled: stacked,
                title: String::new(),
            },
            forecast: metric.forecast.then(|| Toggle {
                label: text("anx_opt_forecast"),
                href: self.href(&[("forecast", (!settings.forecast).then(|| "1".to_string()))]),
                active: settings.forecast && can_forecast,
                disabled: !can_forecast,
                title: if can_forecast {
                    String::new()
                } else {
                    text("anx_forecast_unavailable")
                },
            }),
            note: self.may_annotate.then(|| NoteForm {
                writes: format!("POST {}/analytics/annotations", self.api),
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

    fn visible_anomalies<'b>(&'b self, metric: &'b Metric) -> impl Iterator<Item = &'b Anomaly> {
        self.anomalies
            .iter()
            .filter(move |anomaly| Some(anomaly.metric.as_str()) == metric.anomaly_key)
    }

    fn tiles(&self, current: &Metric) -> Vec<Tile> {
        self.metrics
            .iter()
            .map(|metric| Tile {
                label: metric.label.clone(),
                short: metric.short.clone().unwrap_or_else(|| metric.label.clone()),
                value: metric.value.clone(),
                hint: metric.hint.clone().unwrap_or_default(),
                previous: metric
                    .previous
                    .as_ref()
                    .filter(|_| self.settings.compare)
                    .map(|value| text_with("anx_previous_period", &[("value", value)])),
                color: metric.color,
                href: self.href(&[("metric", Some(metric.id.to_string()))]),
                active: metric.id == current.id,
                tag: metric.tag.clone(),
            })
            .collect()
    }

    fn hero(&self, metric: &Metric) -> Hero {
        let days = self.settings.days();
        let span = if days == 1 {
            text("an_period_24h")
        } else {
            text_with("anx_hero_days", &[("count", &days.to_string())])
        };
        let (delta, tone) = match metric.delta {
            Some(delta) => {
                let percent = format!("{} %", decimal((delta.abs() * 10.0).round() / 10.0, 1));
                let (mark, tone) = if delta.abs() < SMALLEST_CHANGE {
                    ('=', "")
                } else if (delta > 0.0) != metric.invert {
                    (if delta > 0.0 { '▲' } else { '▼' }, "success")
                } else {
                    (if delta > 0.0 { '▲' } else { '▼' }, "error")
                };
                (
                    Some(format!(
                        "{mark} {}",
                        text_with("anx_hero_delta", &[("delta", &percent)])
                    )),
                    tone,
                )
            }
            None => (None, ""),
        };
        let at = self
            .metrics
            .iter()
            .position(|item| item.id == metric.id)
            .unwrap_or_default();
        let neighbour = |at: Option<usize>| {
            at.and_then(|at| self.metrics.get(at))
                .map(|item| self.href(&[("metric", Some(item.id.to_string()))]))
        };
        Hero {
            value: metric.value.clone(),
            label: format!("{} · {span}", metric.label),
            previous: (delta.is_none() && self.settings.compare)
                .then_some(metric.previous.as_ref())
                .flatten()
                .map(|value| text_with("anx_previous_period", &[("value", value)])),
            delta,
            tone,
            before: neighbour(at.checked_sub(1)),
            after: neighbour(Some(at + 1)),
        }
    }

    fn steps(&self, stacked: bool) -> Vec<Toggle> {
        let mut steps = vec![(Step::Auto, "anx_gran_auto")];
        if self.hourly_possible && !stacked {
            steps.push((Step::Hour, "anx_gran_hour"));
        }
        steps.extend([
            (Step::Day, "anx_gran_day"),
            (Step::Week, "anx_gran_week"),
            (Step::Month, "anx_gran_month"),
        ]);
        steps
            .into_iter()
            .map(|(step, label)| Toggle {
                label: text(label),
                href: self.href(&[("step", (step != Step::Auto).then(|| step.id().to_string()))]),
                active: self.settings.step == step,
                disabled: false,
                title: String::new(),
            })
            .collect()
    }

    fn views(&self, metric: &Metric) -> Vec<ViewButton> {
        [
            (ChartView::Line, "line-chart", "anx_view_line"),
            (ChartView::Bar, "bar-chart-2", "anx_view_bar"),
            (
                ChartView::StackChannel,
                "area-chart",
                "anx_view_stack_channel",
            ),
            (
                ChartView::StackCategory,
                "layers",
                "anx_view_stack_category",
            ),
            (ChartView::Table, "table", "anx_view_table"),
        ]
        .into_iter()
        .map(|(view, icon, label)| ViewButton {
            label: text(label),
            icon,
            href: self.href(&[(
                "view",
                (view != ChartView::Line).then(|| view.id().to_string()),
            )]),
            active: self.settings.chart_view == view,
            disabled: view.is_stacked() && metric.breakdown.is_none(),
            is_wide_only: view == ChartView::StackCategory,
        })
        .collect()
    }

    /// At this pace, what the month should end with, when the period holds its start.
    fn month_outlook(&self, metric: &Metric) -> Option<f64> {
        let last = self.dates.last()?;
        let month_start = format!("{}-01", last.get(..7)?);
        let start = self.dates.iter().position(|date| *date == month_start)?;
        let left = days_left_in_month(last);
        if left == 0 {
            return None;
        }
        let done: f64 = metric.daily[start..].iter().sum();
        let foreseen = forecast(&metric.daily, &self.dates, left)?;
        Some(done + foreseen.values.iter().sum::<f64>())
    }

    fn markers(&self, metric: &Metric) -> Vec<Marker> {
        let anomalies = self.visible_anomalies(metric).map(|anomaly| Marker {
            is_note: false,
            icon: if anomaly.direction == "up" {
                "trending-up"
            } else {
                "trending-down"
            },
            date: short_day(&anomaly.date_key),
            text: anomaly_text(anomaly, metric),
            author: None,
            deletes: None,
        });
        let notes = self.annotations.iter().map(|note| Marker {
            is_note: true,
            icon: "sticky-note",
            date: short_day(&note.date_key),
            text: note.label.clone(),
            author: note
                .author_name
                .as_ref()
                .map(|name| text_with("anx_note_by", &[("name", name)])),
            deletes: (self.may_delete_any || note.author_id == self.member_id).then(|| {
                format!(
                    "DELETE {}/analytics/annotations/{}",
                    self.api,
                    urlencoding::encode(&note.id)
                )
            }),
        });
        anomalies.chain(notes).collect()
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

impl Stack {
    fn of(
        breakdown: Option<Breakdown>,
        step: Step,
        view: ChartView,
        format: fn(f64) -> String,
    ) -> Self {
        let Some(breakdown) = breakdown else {
            return Self {
                is_unavailable: false,
                is_empty: true,
                chart: None,
            };
        };
        if !breakdown.available {
            return Self {
                is_unavailable: true,
                is_empty: false,
                chart: None,
            };
        }
        let buckets = bucket_days(&breakdown.dates, step);
        let mut layers: Vec<Layer> = breakdown
            .groups
            .iter()
            .enumerate()
            .map(|(at, group)| Layer {
                label: match (&group.id, &group.name) {
                    (None, _) => text("anx_breakdown_no_category"),
                    (Some(_), Some(name)) if view == ChartView::StackChannel => format!("#{name}"),
                    (Some(_), Some(name)) => name.clone(),
                    (Some(_), None) => text("anx_channel_deleted"),
                },
                color: SERIES[at % SERIES.len()],
                values: aggregate(&group.values, &buckets, Aggregate::Sum),
            })
            .collect();
        if breakdown.other.iter().any(|value| *value > 0.0) {
            layers.push(Layer {
                label: text("anx_breakdown_other"),
                color: SERIES_NEUTRAL,
                values: aggregate(&breakdown.other, &buckets, Aggregate::Sum),
            });
        }
        if layers.is_empty() {
            return Self {
                is_unavailable: false,
                is_empty: true,
                chart: None,
            };
        }
        let names = buckets
            .iter()
            .map(|bucket| bucket_label(&bucket.key, step))
            .collect();
        Self {
            is_unavailable: false,
            is_empty: false,
            chart: Some(stacked(names, layers, &format)),
        }
    }
}

fn facts(metric: &Metric, shaped: &Shaped, step: Step) -> Vec<Fact> {
    let format = metric.format;
    let values = &shaped.values;
    let total: f64 = values.iter().sum();
    let average = if values.is_empty() {
        0.0
    } else {
        total / values.len() as f64
    };
    let (mut peak, mut low) = (0, 0);
    for (at, value) in values.iter().enumerate() {
        if *value > values[peak] {
            peak = at;
        }
        if *value < values[low] {
            low = at;
        }
    }
    let label_at = |at: usize| shaped.labels.get(at).cloned().unwrap_or_default();
    let value_at = |at: usize| values.get(at).copied().unwrap_or_default();
    let fact = |label: String, value: String, sub: String| Fact {
        label,
        value,
        sub,
        tone: "",
        title: String::new(),
    };
    let is_sum = metric.aggregate == Aggregate::Sum;
    let mut facts = vec![fact(
        text(if is_sum {
            "anx_fact_total"
        } else {
            "anx_fact_average"
        }),
        format(if is_sum { total } else { average }),
        String::new(),
    )];
    if is_sum {
        let average_label = match step {
            Step::Hour => "anx_fact_avg_hour",
            Step::Week => "anx_fact_avg_week",
            Step::Month => "anx_fact_avg_month",
            Step::Auto | Step::Day => "anx_fact_avg_day",
        };
        facts.push(fact(
            text(average_label),
            format((average * 10.0).round() / 10.0),
            String::new(),
        ));
    }
    facts.push(fact(
        text("anx_fact_peak"),
        format(value_at(peak)),
        label_at(peak),
    ));
    if !is_sum {
        facts.push(fact(
            text("anx_fact_min"),
            format(value_at(low)),
            label_at(low),
        ));
    }
    let trend = trend_percent(values);
    let tone = match trend {
        Some(trend) if trend.abs() >= SMALLEST_CHANGE => {
            if (trend > 0.0) != metric.invert {
                "success"
            } else {
                "error"
            }
        }
        _ => "",
    };
    facts.push(Fact {
        label: text("anx_fact_trend"),
        value: trend.map_or_else(
            || text("anx_delta_new"),
            |trend| change_in(trend, "percent", "n"),
        ),
        sub: text("anx_trend_vs_start"),
        tone,
        title: text("anx_trend_vs_start"),
    });
    facts
}

fn anomaly_text(anomaly: &Anomaly, metric: &Metric) -> String {
    let format = metric.format;
    let key = if anomaly.direction == "up" {
        "anx_anomaly_up"
    } else {
        "anx_anomaly_down"
    };
    let base = text_with(
        key,
        &[
            ("value", &format(anomaly.value)),
            ("expected", &format(anomaly.expected)),
        ],
    );
    let Some(driver) = &anomaly.driver else {
        return base;
    };
    let channel = driver
        .name
        .clone()
        .unwrap_or_else(|| text("anx_channel_deleted"));
    let share = format!("{} %", written_number(driver.share));
    format!(
        "{base}, {}",
        text_with(
            "anx_anomaly_driver",
            &[("channel", &channel), ("share", &share)]
        )
    )
}

/// `14 h`, or `21/12 14 h` over several days.
fn hour_label(key: &str, days: u32) -> String {
    let (day, hour) = key.split_once(' ').unwrap_or((key, "0"));
    let hour = format!("{} h", hour.parse::<u32>().unwrap_or_default());
    if days > 1 {
        format!("{} {hour}", short_day(day))
    } else {
        hour
    }
}

const MONTHS_FR: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
    "déc.",
];
const MONTHS_EN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// `3 déc.`, or `Dec 3` in English.
pub fn day_and_month(key: &str) -> String {
    let day: u32 = key.get(8..10).and_then(|day| day.parse().ok()).unwrap_or(1);
    let month: usize = key
        .get(5..7)
        .and_then(|month| month.parse().ok())
        .unwrap_or(1);
    if current_lang().code() == "fr" {
        format!("{day} {}", MONTHS_FR[month.clamp(1, 12) - 1])
    } else {
        format!("{} {day}", MONTHS_EN[month.clamp(1, 12) - 1])
    }
}

fn bucket_label(key: &str, step: Step) -> String {
    match step {
        Step::Week => text_with("anx_week_of", &[("date", &short_day(key))]),
        Step::Month => {
            let month: usize = key
                .get(5..7)
                .and_then(|month| month.parse().ok())
                .unwrap_or(1);
            let year = key.get(2..4).unwrap_or_default();
            let names = if current_lang().code() == "fr" {
                MONTHS_FR
            } else {
                MONTHS_EN
            };
            format!("{} {year}", names[month.clamp(1, 12) - 1])
        }
        _ => short_day(key),
    }
}
