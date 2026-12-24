//! What the bot answers about the plans of the servers.
use std::collections::HashMap;

use runique::prelude::*;

use super::{WITH_STRIPE, instant};
use crate::layout::{
    figures::{Bars, Fact, NOTHING, Ranked},
    searched_list::ListTools,
};
use pages_core::dashboard::shared::writing::{
    local_dates::LocalDate,
    translated_texts::{number, text, text_with},
};

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Answer {
    /// Stripe is set up.
    pub(super) enabled: bool,
    pub(super) plans: Vec<Plan>,
    counts: HashMap<String, usize>,
    /// How long a free trial lasts, in days.
    pub(super) trial_days: i64,
    pub(super) subscriptions: usize,
    pub(super) trials: usize,
    pub(super) guilds: Vec<Server>,
}

#[derive(Clone, Deserialize, Serialize)]
pub(super) struct Plan {
    key: String,
    pub(super) name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Server {
    pub(super) id: String,
    pub(super) name: Option<String>,
    /// The bot is on it.
    pub(super) present: bool,
    pub(super) plan: String,
    pub(super) access_type: String,
    pub(super) access_expires_at: Option<DateTime<Utc>>,
    pub(super) stripe_customer_id: Option<String>,
    pub(super) stripe_subscription_id: Option<String>,
    pub(super) stripe_subscription_status: Option<String>,
    stripe_current_period_end: Option<DateTime<Utc>>,
    pub(super) stripe_cancel_at_period_end: bool,
    pub(super) trial: Option<Trial>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Trial {
    discord_user_id: String,
    /// Or only held by a payment left before its end.
    consumed: bool,
}

impl Answer {
    pub(super) fn count_of(&self, plan: &str) -> usize {
        self.counts.get(plan).copied().unwrap_or_default()
    }

    pub(super) fn bars(&self) -> Bars {
        let plans = self.plans.iter().map(|plan| {
            let label = format!("{} ({})", plan.name, plan.key);
            Ranked::new(label, self.count_of(&plan.key) as f64)
        });
        Bars::of(plans.collect(), "cns_bil_none")
    }

    pub(super) fn tools(&self) -> ListTools {
        let shown = |kept: &dyn Fn(&Server) -> bool| {
            let servers = self.guilds.iter().filter(|server| !server.is_idle());
            servers.filter(|server| kept(server)).count()
        };
        let all = ListTools::of(
            "cns_bil_search",
            ("cns_result_one", "cns_result_many"),
            &[("", "cns_filter_all", shown(&|_| true))],
        );
        let tools = self.plans.iter().fold(all, |tools, plan| {
            let count = shown(&|server| server.plan == plan.key);
            tools.and(plan.key.clone(), plan.name.clone(), count)
        });
        tools.and(
            WITH_STRIPE.to_string(),
            text("cns_bil_with_stripe"),
            shown(&|server| server.stripe_subscription_id.is_some()),
        )
    }
}

impl Server {
    pub(super) fn said(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id)
    }

    pub(super) fn is_idle(&self) -> bool {
        !self.present && self.stripe_subscription_id.is_none()
    }

    /// `Consommé (1539…)`.
    pub(super) fn trial(&self, days: i64) -> String {
        match &self.trial {
            Some(trial) => {
                let name = if trial.consumed {
                    "cns_bil_trial_used"
                } else {
                    "cns_bil_trial_held"
                };
                text_with(name, &[("id", &trial.discord_user_id)])
            }
            None => text_with("cns_bil_trial_free", &[("n", &number(days))]),
        }
    }

    pub(super) fn facts(&self, trial_days: i64) -> Vec<Fact> {
        let status = self.stripe_subscription_status.clone();
        let mut status = status.unwrap_or_else(|| text("cns_bil_no_subscription"));
        if self.stripe_cancel_at_period_end {
            status = text_with("cns_bil_cancelled", &[("status", &status)]);
        }
        let mut facts = vec![Fact::said("cns_bil_stripe_status", status)];
        if let Some(id) = &self.stripe_subscription_id {
            let end = self.stripe_current_period_end.as_ref();
            facts.push(Fact::code("cns_bil_subscription", id.clone()));
            facts.push(Fact::dated(
                "cns_bil_period_end",
                end.map_or_else(|| LocalDate::said(NOTHING.to_string()), instant),
            ));
        }
        facts.push(Fact::said("cns_bil_trial", self.trial(trial_days)));
        facts
    }
}
