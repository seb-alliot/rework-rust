//! What the bot answers about the use of the dashboard.
use runique::prelude::*;

use super::share_of;
use crate::analytics::{
    dashboard_use::usage_details::Detail,
    names::{feature_name, page_name},
    wording::{Line, count_of, time_spent},
};
use pages_core::dashboard::shared::writing::translated_texts::{number, percent, text_with};

/// What `/api/admin/analytics/dashboard-usage` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Usage {
    pub(super) totals: Totals,
    pub(super) previous_totals: Option<Totals>,
    pub(super) daily: Vec<Day>,
    pub(super) pages: Vec<Opened>,
    pub(super) features: Vec<Opened>,
    pub(super) tabs: Vec<Tab>,
    pub(super) dimensions: Vec<Detail>,
    pub(super) health: Vec<Health>,
}

#[derive(Deserialize)]
pub(super) struct Totals {
    #[serde(flatten)]
    pub(super) counts: Counts,
    pub(super) sessions: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Counts {
    pub(super) views: i64,
    pub(super) visitor_days: i64,
    pub(super) guilds: i64,
    pub(super) active_ms: i64,
    pub(super) saves: i64,
    pub(super) save_errors: i64,
    pub(super) api_errors: i64,
    pub(super) blocked: i64,
    pub(super) exits: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Day {
    pub(super) date_key: String,
    pub(super) views: i64,
    pub(super) visitor_days: i64,
    sessions: i64,
    pub(super) saves: i64,
}

/// A page, or a module and all its pages.
#[derive(Deserialize)]
pub(super) struct Opened {
    /// Empty for a module.
    #[serde(default)]
    pub(super) page: String,
    pub(super) feature: String,
    #[serde(flatten)]
    pub(super) counts: Counts,
}

#[derive(Deserialize)]
pub(super) struct Tab {
    pub(super) page: String,
    pub(super) tab: String,
    pub(super) views: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Health {
    pub(super) page: String,
    pub(super) latency_samples: i64,
    pub(super) latency_ms: i64,
    pub(super) slow_share: f64,
    pub(super) api_errors: i64,
    pub(super) js_errors: i64,
    pub(super) route_load_ms: i64,
    pub(super) route_loads: i64,
}

impl Counts {
    /// The time a view was looked at, in milliseconds.
    pub(super) fn time_by_view(&self) -> f64 {
        if self.views > 0 {
            self.active_ms as f64 / self.views as f64
        } else {
            0.0
        }
    }
}

impl Day {
    pub(super) fn count_of(&self, curve: &str) -> f64 {
        let count = match curve {
            "visitorDays" => self.visitor_days,
            "sessions" => self.sessions,
            "saves" => self.saves,
            _ => self.views,
        };
        count as f64
    }
}

impl Opened {
    pub(super) fn feature_line(&self) -> Line {
        let counts = &self.counts;
        let about = text_with(
            "cns_an_use_features_sub",
            &[
                (
                    "visitors",
                    &count_of(counts.visitor_days, "cns_an_visitors"),
                ),
                ("servers", &count_of(counts.guilds, "cns_result")),
                ("time", &time_spent(counts.time_by_view())),
                ("saves", &count_of(counts.saves, "cns_an_saves")),
            ],
        );
        Line::count(feature_name(&self.feature), counts.views).sub(about)
    }

    pub(super) fn exits(&self) -> Line {
        let Counts { exits, views, .. } = self.counts;
        let share = percent(share_of(exits, views), 1);
        let share = text_with("cns_an_use_of_views", &[("share", &share)]);
        let said = format!("{} · {share}", number(exits));
        Line::new(page_name(&self.page), exits as f64, said)
    }
}
