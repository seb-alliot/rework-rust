//! The two periods side by side: the figures, the sentence that sums them up,
//! the curve and the table.
use super::{
    METRICS, TableRow, WEEK_DAYS,
    asked::Asking,
    bot_answers::{Answer, Daily, Day},
    metric_label,
};
use crate::{
    drawing::chart_card::{SERIES, day_and_month, relative_delta, written_minutes, written_number},
    tools::filters::Settings,
};
use pages_core::dashboard::shared::{
    figures::{
        charts::{Chart, Kind, Plot, Series},
        measures::{Change, MetricTab},
    },
    writing::translated_texts::{change_in, text, text_with},
};

pub(super) struct Comparison<'a> {
    pub(super) answer: &'a Answer,
    pub(super) asking: Asking,
    /// The measure of the curve.
    pub(super) metric: &'static str,
}

fn written(metric: &str) -> fn(f64) -> String {
    if metric == "voiceMinutes" {
        written_minutes
    } else {
        written_number
    }
}

impl Comparison<'_> {
    fn current(&self, metric: &str) -> f64 {
        if metric == "activeMembers" {
            self.answer.active_members.current
        } else {
            self.answer.this_week.of(metric)
        }
    }

    fn reference(&self, metric: &str) -> f64 {
        if metric == "activeMembers" {
            self.answer.active_members.previous_to_date
        } else if self.asking.to_date {
            self.answer.last_week_to_date.of(metric)
        } else {
            self.answer.last_week.of(metric)
        }
    }

    fn change(&self, metric: &str) -> String {
        match relative_delta(self.current(metric), self.reference(metric)) {
            Some(delta) => change_in(delta, "percent", "n"),
            None => text("anx_delta_new"),
        }
    }

    pub(super) fn figures(&self, settings: &Settings) -> Vec<MetricTab> {
        METRICS
            .iter()
            .enumerate()
            .map(|(at, (id, label))| {
                let mut tab =
                    MetricTab::new(text(label), written(id)(self.current(id)), &[], SERIES[at]);
                let mut moved = Change::since(self.current(id), self.reference(id));
                if matches!(*id, "leaves" | "sanctions") {
                    moved = moved.inverted();
                }
                tab.change = Some(moved);
                tab.hint = (*id == "activeMembers").then(|| text("anx_pc_active_hint"));
                tab.href = self.asking.href(settings, id, self.asking);
                tab.active = *id == self.metric;
                tab
            })
            .collect()
    }

    pub(super) fn headline(&self) -> String {
        let reference_label = self.asking.reference_name(self.asking.back);
        text_with(
            "anx_pc_headline",
            &[
                ("metric", &text(metric_label(self.metric)).to_lowercase()),
                ("change", &self.change(self.metric)),
                ("reference", &reference_label.to_lowercase()),
                (
                    "scope",
                    &if self.asking.to_date {
                        text_with(
                            "anx_pc_scope_to_date",
                            &[("days", &self.answer.ranges.current.elapsed_days.to_string())],
                        )
                    } else {
                        text("anx_pc_scope_full")
                    },
                ),
            ],
        )
    }

    pub(super) fn description(&self) -> String {
        if self.asking.to_date {
            text_with(
                "anx_pc_to_date_desc",
                &[(
                    "end",
                    &day_and_month(&self.answer.ranges.previous.to_date_end),
                )],
            )
        } else {
            text("anx_pc_full_desc")
        }
    }

    /// A period day by day, added up when asked.
    fn along(&self, pick: fn(&Daily) -> Option<&Day>) -> Vec<Option<f64>> {
        let values = self
            .answer
            .daily
            .iter()
            .map(|day| pick(day).map(|day| day.of(self.metric)));
        // An added-up head count means nothing: the active members stay by day.
        if !self.asking.cumulative || self.metric == "activeMembers" {
            return values.collect();
        }
        let mut sum = 0.0;
        values
            .map(|value| {
                value.map(|value| {
                    sum += value;
                    sum
                })
            })
            .collect()
    }

    /// `None` without any day to draw.
    pub(super) fn chart(&self, current_label: &str) -> Option<Chart> {
        if self.answer.daily.is_empty() {
            return None;
        }
        let reference_label = self.asking.reference_name(self.asking.back);
        let span_of =
            |start: &str, end: &str| format!("({} – {})", day_and_month(start), day_and_month(end));
        let written_now = written(self.metric);
        Some(
            Plot {
                color: SERIES[0],
                names: self
                    .answer
                    .daily
                    .iter()
                    .map(|day| {
                        if self.asking.is_month {
                            (day.index + 1).to_string()
                        } else {
                            WEEK_DAYS
                                .get(day.index)
                                .map(|name| text(name))
                                .unwrap_or_default()
                        }
                    })
                    .collect(),
                series: vec![
                    Series {
                        label: format!(
                            "{current_label} {}",
                            span_of(
                                &self.answer.ranges.current.start,
                                &self.answer.ranges.current.end
                            )
                        ),
                        kind: Kind::Main,
                        values: self.along(|day| day.current.as_ref()),
                    },
                    Series {
                        label: format!(
                            "{reference_label} {}",
                            span_of(
                                &self.answer.ranges.previous.start,
                                &self.answer.ranges.previous.end
                            )
                        ),
                        kind: Kind::Previous,
                        values: self.along(|day| day.previous.as_ref()),
                    },
                ],
                range: None,
                has_bars: false,
                written: &written_now,
            }
            .draw(),
        )
    }

    pub(super) fn rows(&self) -> Vec<TableRow> {
        METRICS
            .iter()
            .map(|(id, label)| {
                let shown = written(id);
                TableRow {
                    label: text(label),
                    current: shown(self.current(id)),
                    to_date: shown(if *id == "activeMembers" {
                        self.answer.active_members.previous_to_date
                    } else {
                        self.answer.last_week_to_date.of(id)
                    }),
                    whole: if *id == "activeMembers" {
                        "–".to_string()
                    } else {
                        shown(self.answer.last_week.of(id))
                    },
                    change: self.change(id),
                }
            })
            .collect()
    }
}
