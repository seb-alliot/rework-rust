//! What the address asks to compare.
use runique::prelude::*;

use super::TAB;
use crate::tools::filters::Settings;
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// How far back the reference may be.
pub(super) const FURTHEST: u32 = 5;

/// What the address says of the comparison.
#[derive(Deserialize, Default)]
pub struct Asked {
    /// `month`, or the week.
    span: Option<String>,
    /// How many weeks or months back the reference is.
    pub(super) back: Option<u32>,
    /// `1`: against the whole reference, not to date.
    whole: Option<String>,
    /// `1`: day by day, not added up.
    pub(super) daily: Option<String>,
}

/// The comparison asked, with the address of each change.
#[derive(Clone, Copy)]
pub(super) struct Asking {
    pub(super) is_month: bool,
    pub(super) back: u32,
    pub(super) to_date: bool,
    pub(super) cumulative: bool,
}

impl Asking {
    pub(super) fn of(asked: &Asked) -> Self {
        Self {
            is_month: asked.span.as_deref() == Some("month"),
            back: asked.back.unwrap_or(1).clamp(1, FURTHEST),
            to_date: asked.whole.as_deref() != Some("1"),
            cumulative: asked.daily.as_deref() != Some("1"),
        }
    }

    /// The link to this view with `changed` made to the comparison.
    pub(super) fn href(&self, settings: &Settings, metric: &str, changed: Self) -> String {
        let on = |is: bool| (!is).then(|| "1".to_string());
        settings.href(
            TAB,
            &[
                ("metric", Some(metric.to_string())),
                ("span", changed.is_month.then(|| "month".to_string())),
                ("back", (changed.back > 1).then(|| changed.back.to_string())),
                ("whole", on(changed.to_date)),
                ("daily", on(changed.cumulative)),
            ],
        )
    }

    pub(super) fn with(&self, change: impl FnOnce(&mut Self)) -> Self {
        let mut changed = *self;
        change(&mut changed);
        changed
    }

    pub(super) fn reference_name(&self, back: u32) -> String {
        let count = back.to_string();
        match (self.is_month, back) {
            (false, 1) => text("anx_pc_last_week"),
            (false, _) => text_with("anx_pc_weeks_ago", &[("n", &count)]),
            (true, 1) => text("anx_pc_last_month"),
            (true, _) => text_with("anx_pc_months_ago", &[("n", &count)]),
        }
    }
}
