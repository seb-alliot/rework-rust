//! What several pages show of a measure: a score and its color, a figure and how
//! it moved, the tab that picks the curve below.
use runique::prelude::Serialize;

use super::charts;
use crate::dashboard::shared::writing::translated_texts::{change_in, decimal, text};

/// Under it, a change is none.
const SMALLEST_CHANGE: f64 = 0.05;

/// Out of 100, as `components/dashboard/score.html` takes it.
#[derive(Serialize)]
pub struct Score {
    pub value: i64,
    pub tone: &'static str,
}

impl Score {
    pub fn of(value: i64) -> Self {
        Self {
            value,
            tone: match value {
                80.. => "success",
                60.. => "primary",
                40.. => "warning",
                _ => "danger",
            },
        }
    }
}

/// A figure alone, shown by `components/analytics/figures.html`.
#[derive(Serialize)]
pub struct Figure {
    label: String,
    value: String,
    hint: String,
    change: Option<Change>,
}

#[derive(Serialize)]
pub struct Change {
    text: String,
    /// `up`, `down` or `flat`.
    direction: &'static str,
    /// Whether it is good news, `up`, or bad, `down`: as `direction` unless
    /// the measure is better lower, a delay.
    verdict: &'static str,
}

impl Figure {
    pub fn new(label: &str, value: String) -> Self {
        Self {
            label: text(label),
            value,
            hint: String::new(),
            change: None,
        }
    }

    pub fn hint(self, hint: String) -> Self {
        Self { hint, ..self }
    }

    /// Says how it moved, worked out by the page: in points, inverted…
    pub fn changed(self, change: Option<Change>) -> Self {
        Self { change, ..self }
    }

    /// Compares `now` with the day before, if there is one.
    pub fn since(self, now: f64, before: Option<f64>) -> Self {
        let change = before.map(|before| Change::since(now, before));
        Self { change, ..self }
    }
}

impl Change {
    /// In percent of `before`; `new` when there was nothing.
    pub fn since(now: f64, before: f64) -> Self {
        if before > 0.0 {
            Self::percent((now - before) / before * 100.0)
        } else if now == before {
            Self::percent(0.0)
        } else {
            Self {
                text: text("anx_delta_new"),
                direction: "flat",
                verdict: "flat",
            }
        }
    }

    pub fn percent(delta: f64) -> Self {
        Self::new(delta, "percent", "n")
    }

    pub fn points(delta: f64) -> Self {
        Self::new(delta, "anx_unit_points", "value")
    }

    /// In the measure's own unit, a count: `+12`.
    pub fn absolute(delta: f64) -> Self {
        let written = decimal(delta.abs(), 1);
        let (text, direction) = if written == "0" {
            ("=".to_string(), "flat")
        } else if delta > 0.0 {
            (format!("+{written}"), "up")
        } else {
            (format!("−{written}"), "down")
        };
        Self {
            text,
            direction,
            verdict: direction,
        }
    }

    /// For a measure better lower: going up is bad news.
    pub fn inverted(self) -> Self {
        let verdict = match self.direction {
            "up" => "down",
            "down" => "up",
            flat => flat,
        };
        Self { verdict, ..self }
    }

    fn new(delta: f64, unit: &str, key: &str) -> Self {
        let direction = if delta.abs() < SMALLEST_CHANGE {
            "flat"
        } else if delta > 0.0 {
            "up"
        } else {
            "down"
        };
        Self {
            text: change_in(delta, unit, key),
            direction,
            verdict: direction,
        }
    }
}

/// A figure that picks the curve below it: `components/analytics/metric_tabs.html`.
#[derive(Serialize)]
pub struct MetricTab {
    pub label: String,
    pub value: String,
    pub change: Option<Change>,
    /// Said under it, small.
    pub hint: Option<String>,
    /// The points of its small curve.
    pub spark: Option<String>,
    pub color: &'static str,
    pub href: String,
    pub active: bool,
}

impl MetricTab {
    pub fn new(label: String, value: String, recent: &[f64], color: &'static str) -> Self {
        Self {
            label,
            value,
            change: None,
            hint: None,
            spark: charts::spark(recent),
            color,
            href: String::new(),
            active: false,
        }
    }
}

/// A link of `components/navigation/page_tabs.html` or `actions/filters.html`.
#[derive(Serialize)]
pub struct PageTab {
    pub label: String,
    pub icon: &'static str,
    pub href: String,
    pub active: bool,
}

/// A tab with what waits in it, if any.
#[derive(Serialize)]
pub struct CountedTab {
    pub label: String,
    pub icon: &'static str,
    pub href: String,
    pub active: bool,
    pub count: Option<String>,
}
