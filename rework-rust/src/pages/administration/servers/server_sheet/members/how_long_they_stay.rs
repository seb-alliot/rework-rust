//! How long the members stay.
use chrono::NaiveDate;
use runique::prelude::*;

use super::{USUAL_EMPTY, bot_answers::Cohort};
use crate::layout::figures::{Bars, NOTHING, Ranked};
use page_planning::clock::month_and_year;
use pages_core::dashboard::shared::writing::translated_texts::{number, percent, text_with};

/// Out of 100, what a server keeps of those who join.
const WELL_KEPT: f64 = 70.0;

const BARELY_KEPT: f64 = 40.0;

#[derive(Serialize)]
pub(super) struct Month {
    pub(super) name: String,
    pub(super) joined: String,
    kept: [Kept; 4],
}

#[derive(Serialize)]
struct Kept {
    value: String,
    tone: &'static str,
}

/// A ranking whose heading shows only with something under it.
pub(super) fn filled<T>(
    items: impl Iterator<Item = T>,
    ranked: impl Fn(T) -> Ranked,
    first: usize,
) -> Option<Bars> {
    let items: Vec<Ranked> = items.map(ranked).collect();
    (!items.is_empty())
        .then(|| Bars::written(items, USUAL_EMPTY, first, |value| number(value as i64)))
}

/// `82,5 %`, or a dash.
pub(super) fn retention_text(value: Option<f64>) -> String {
    value.map_or_else(|| NOTHING.to_string(), |value| percent(value, 1))
}

pub(super) fn retention(value: Option<f64>) -> String {
    text_with("cns_retention", &[("rate", &retention_text(value))])
}

impl Month {
    pub(super) fn of(cohort: &Cohort) -> Self {
        let first = format!("{}-01", cohort.month).parse::<NaiveDate>();
        Self {
            name: first.map_or_else(|_| cohort.month.clone(), month_and_year),
            joined: number(cohort.joined),
            kept: [cohort.d1, cohort.d7, cohort.d30, cohort.still_here].map(Kept::of),
        }
    }
}

impl Kept {
    pub(super) fn of(value: Option<f64>) -> Self {
        Self {
            value: retention_text(value),
            tone: match value {
                None => "neutral",
                Some(value) if value >= WELL_KEPT => "success",
                Some(value) if value >= BARELY_KEPT => "warning",
                Some(_) => "danger",
            },
        }
    }
}
