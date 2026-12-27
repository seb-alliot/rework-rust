//! What the dashboard reads of the revenue.
use std::collections::BTreeMap;

use runique::prelude::*;

use super::{Day, ListedLastInvoice, PaidPlan, Paying};
use guild_core::modules::plan::plan_named;

/// What the servers pay each month, whole and by part.
pub(super) struct Shares {
    pub(super) all: Paying,
    pub(super) monthly: Paying,
    pub(super) yearly: Paying,
    pub(super) by_plan: BTreeMap<&'static str, Paying>,
}

impl Shares {
    pub(super) fn of(paying: &[PaidPlan]) -> Self {
        let mut shares = Self {
            all: Paying::default(),
            monthly: Paying::default(),
            yearly: Paying::default(),
            // Plans no longer sold only show while a server still has one.
            by_plan: BTreeMap::from([("PLUS", Paying::default()), ("CUSTOM", Paying::default())]),
        };
        for (plan, interval, servers, cents) in paying {
            let interval = match interval.as_deref() {
                Some("year") => &mut shares.yearly,
                _ => &mut shares.monthly,
            };
            interval.add(*servers, *cents);
            let plan = shares.by_plan.entry(plan_named(plan)).or_default();
            plan.add(*servers, *cents);
            shares.all.add(*servers, *cents);
        }
        shares
    }
}

/// What made the monthly income change over the period.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Waterfall {
    pub(super) mrr_start_cents: i64,
    pub(super) new_cents: i64,
    pub(super) expansion_cents: i64,
    pub(super) contraction_cents: i64,
    pub(super) churn_cents: i64,
    pub(super) reactivation_cents: i64,
    pub(super) residual_cents: i64,
    pub(super) mrr_end_cents: i64,
}

#[derive(Serialize)]
pub(super) struct ByInterval {
    pub(super) month: Paying,
    pub(super) year: Paying,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Comparison {
    pub(super) mrr_cents_delta: i64,
    pub(super) collected_cents_delta: i64,
    pub(super) paying_guilds_delta: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RevenueAnswer {
    pub(super) mrr_cents: i64,
    pub(super) arr_cents: i64,
    pub(super) arpa_cents: i64,
    pub(super) collected_cents: i64,
    pub(super) paying_guilds: i64,
    pub(super) series: Vec<Day>,
    pub(super) waterfall: Waterfall,
    pub(super) by_interval: ByInterval,
    pub(super) by_plan: BTreeMap<&'static str, Paying>,
    pub(super) recent_invoices: Vec<ListedLastInvoice>,
    /// Only when the period before is asked too.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) comparison: Option<Comparison>,
}
