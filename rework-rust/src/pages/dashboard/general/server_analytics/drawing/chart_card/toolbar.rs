//! Above the curve: the figures that pick the measure, the steps and the drawings.
use runique::prelude::*;

use super::{
    Card,
    metrics::{Metric, ServerTag},
    written_figures::SMALLEST_CHANGE,
};
use crate::{
    drawing::time_series::{Step, days_left_in_month, forecast},
    tools::filters::ChartView,
};
use pages_core::dashboard::shared::writing::translated_texts::{decimal, text, text_with};

/// A figure on top, which picks the measure.
#[derive(Serialize)]
pub(super) struct Tile {
    pub(super) label: String,
    short: String,
    pub(super) value: String,
    hint: String,
    /// The value of the period before, when it is compared.
    pub(super) previous: Option<String>,
    pub(super) color: &'static str,
    href: String,
    active: bool,
    tag: Option<ServerTag>,
}

/// The big figure a phone shows.
#[derive(Serialize)]
pub(super) struct Hero {
    pub(super) value: String,
    pub(super) label: String,
    delta: Option<String>,
    /// `success`, `error` or empty.
    tone: &'static str,
    pub(super) previous: Option<String>,
    before: Option<String>,
    after: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Toggle {
    pub(super) label: String,
    pub(super) href: String,
    pub(super) active: bool,
    pub(super) disabled: bool,
    pub(super) title: String,
}

#[derive(Serialize)]
pub(super) struct ViewButton {
    pub(super) label: String,
    icon: &'static str,
    href: String,
    active: bool,
    disabled: bool,
    is_wide_only: bool,
}

impl Card<'_> {
    pub(super) fn tiles(&self, current: &Metric) -> Vec<Tile> {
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

    pub(super) fn hero(&self, metric: &Metric) -> Hero {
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

    pub(super) fn steps(&self, stacked: bool) -> Vec<Toggle> {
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

    pub(super) fn views(&self, metric: &Metric) -> Vec<ViewButton> {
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
    pub(super) fn month_outlook(&self, metric: &Metric) -> Option<f64> {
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
}
