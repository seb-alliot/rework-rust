//! What the bot answers about the modules.
use runique::prelude::*;

use super::{SMALLEST_TREND, page_content::Badge};
use crate::{
    analytics::{names::GENERAL, wording::count_of},
    layout::figures::NOTHING,
};
use pages_core::dashboard::shared::writing::translated_texts::{percent, text};

/// What `/api/admin/analytics/module-fleet` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Fleet {
    pub(super) total_guilds: i64,
    pub(super) modules: Vec<Module>,
    pub(super) daily: Vec<Day>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Module {
    /// Its key, or `core` for the commands of none.
    pub(super) module: String,
    pub(super) enabled_guilds: i64,
    pub(super) activation_rate: f64,
    pub(super) used_guilds: i64,
    commands: i64,
    pub(super) api_calls: i64,
    events: i64,
    pub(super) total_usage: i64,
    pub(super) previous_usage: i64,
    pub(super) user_days: i64,
    pub(super) executions: i64,
    pub(super) avg_execution_ms: i64,
    pub(super) max_execution_ms: i64,
    pub(super) errors: i64,
    pub(super) error_rate: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Day {
    pub(super) date_key: String,
    pub(super) usage: i64,
}

/// How many views the pages of each module had in the dashboard.
#[derive(Deserialize)]
pub(super) struct Usage {
    pub(super) features: Vec<Feature>,
}

#[derive(Deserialize)]
pub(super) struct Feature {
    pub(super) feature: String,
    pub(super) views: i64,
}

impl Module {
    pub(super) fn is_used(&self) -> bool {
        self.total_usage > 0
    }

    /// On somewhere, and used nowhere.
    pub(super) fn is_idle(&self) -> bool {
        self.enabled_guilds > 0 && self.total_usage == 0
    }

    pub(super) fn has_errors(&self) -> bool {
        self.errors > 0
    }

    pub(super) fn is_general(&self) -> bool {
        self.module == GENERAL
    }

    /// How its usage moved, in percents; `None` for what nobody used before.
    fn trend(&self) -> Option<f64> {
        match (self.previous_usage, self.total_usage) {
            (0, 0) => Some(0.0),
            (0, _) => None,
            (before, now) => Some((now - before) as f64 / before as f64 * 100.0),
        }
    }

    /// `+12 %`, `stable` or `nouveau`.
    pub(super) fn said_trend(&self) -> String {
        match self.trend() {
            None => text("cns_an_mod_new"),
            Some(trend) if trend.abs() < SMALLEST_TREND => text("cns_an_mod_steady"),
            Some(trend) => {
                let sign = if trend > 0.0 { "+" } else { "" };
                format!("{sign}{}", percent(trend, 0))
            }
        }
    }

    pub(super) fn badge(&self) -> Badge {
        let (label, tone) = match self.trend() {
            Some(_) if self.total_usage == 0 && self.previous_usage == 0 => {
                (NOTHING.to_string(), "")
            }
            None => (text("cns_an_mod_new_badge"), "info"),
            Some(trend) if trend.abs() < SMALLEST_TREND => (self.said_trend(), ""),
            Some(trend) if trend > 0.0 => (self.said_trend(), "success"),
            Some(_) => (self.said_trend(), "warning"),
        };
        Badge { label, tone }
    }

    /// `12 commandes · 3 interactions`.
    pub(super) fn said_usage(&self) -> String {
        let commands = count_of(self.commands, "cns_an_commands");
        format!(
            "{commands} · {}",
            count_of(self.events, "cns_an_interactions")
        )
    }
}
