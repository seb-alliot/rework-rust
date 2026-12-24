//! What the bot answers about the visits and the setups.
use std::collections::BTreeMap;

use runique::prelude::*;

use super::STEPS;
use crate::analytics::wording::{Line, exact_percent};
use pages_core::dashboard::shared::writing::translated_texts::{duration, text, text_with};

/// What `/api/admin/analytics/funnel` answers.
#[derive(Deserialize)]
pub(super) struct Funnel {
    pub(super) steps: Vec<Step>,
    pub(super) sources: BTreeMap<String, Source>,
    pub(super) contents: BTreeMap<String, Button>,
    pub(super) comparison: Option<Before>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Step {
    pub(super) step: String,
    label: String,
    pub(super) count: i64,
    conversion_from_prev: f64,
    pub(super) conversion_from_first: f64,
    pub(super) median_duration_seconds: Option<i64>,
}

/// The same steps, the period before.
#[derive(Deserialize)]
pub(super) struct Before {
    pub(super) steps: Vec<Step>,
}

#[derive(Deserialize)]
pub(super) struct Source {
    pub(super) visits: i64,
    pub(super) joins: i64,
    pub(super) paid: i64,
}

/// A button of the site that invites the bot.
#[derive(Deserialize)]
pub(super) struct Button {
    pub(super) clicks: i64,
    pub(super) joins: i64,
    pub(super) paid: i64,
}

/// What `/api/admin/analytics/funnel/onboarding` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Setups {
    pub(super) total_started: i64,
    pub(super) total_completed: i64,
    pub(super) completion_rate: f64,
    pub(super) median_duration_seconds: Option<i64>,
    pub(super) step_drop_offs: Vec<DropOff>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DropOff {
    pub(super) step: String,
    pub(super) count: i64,
    pub(super) drop_off_rate: f64,
}

impl Step {
    /// In the language of the page; as it came for one added since.
    fn name(&self) -> String {
        STEPS
            .iter()
            .find(|(step, _)| *step == self.step)
            .map_or_else(|| self.label.clone(), |(_, name)| text(name))
    }

    pub(super) fn line(&self, at: usize) -> Line {
        let of_previous = (at > 0).then(|| {
            let share = exact_percent(self.conversion_from_prev);
            text_with("cns_an_acq_of_previous", &[("share", &share)])
        });
        let median = self
            .median_duration_seconds
            .map(|seconds| text_with("cns_an_acq_median", &[("time", &duration(seconds as f64))]));
        let said: Vec<String> = of_previous.into_iter().chain(median).collect();
        Line::count(self.name(), self.count).sub(said.join(" · "))
    }
}

impl Button {
    pub(super) fn is_idle(&self) -> bool {
        self.clicks == 0 && self.joins == 0 && self.paid == 0
    }
}
