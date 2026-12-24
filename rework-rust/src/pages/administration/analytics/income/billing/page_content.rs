//! What the page shows of what is asked.
use runique::prelude::*;

use super::{
    CUSTOM, PATH, WITH_STRIPE,
    bot_answers::{Answer, Plan, Server},
    instant,
};
use crate::layout::{
    figures::{Bars, Fact, StillFigure},
    searched_list::ListTools,
};
use pages_core::dashboard::shared::{
    page::page_links::query_of,
    writing::{
        local_dates::DatedText,
        translated_texts::{Texts, text, text_with},
    },
};

/// What `pages/administration/billing.html` shows.
#[derive(Serialize)]
pub(super) struct Billing {
    pub(super) failure: Option<String>,
    pub(super) has_stripe: bool,
    pub(super) figures: Vec<StillFigure>,
    pub(super) plans: Option<Bars>,
    pub(super) tools: ListTools,
    /// Shows the servers left out.
    pub(super) gone: String,
    pub(super) rows: Vec<Row>,
    pub(super) panel: Option<Panel>,
    pub(super) text: Texts,
}

#[derive(Serialize)]
pub(super) struct Row {
    pub(super) id: String,
    pub(super) name: String,
    is_present: bool,
    /// Left by the bot, without a subscription.
    is_idle: bool,
    pub(super) plan: String,
    tone: &'static str,
    states: String,
    access: String,
    until: Option<DatedText>,
    subscription: Option<Subscription>,
    pub(super) trial: String,
    opens: String,
}

#[derive(Serialize)]
struct Subscription {
    status: String,
    tone: &'static str,
}

/// A server opened beside the list.
#[derive(Serialize)]
pub(super) struct Panel {
    pub(super) id: String,
    pub(super) name: String,
    is_present: bool,
    pub(super) plan: String,
    tone: &'static str,
    pub(super) plans: Vec<Plan>,
    /// Where `{plan}` is the one picked.
    apply: String,
    change_question: String,
    facts: Vec<Fact>,
    has_stripe: bool,
    is_subscribed: bool,
    has_trial: bool,
    is_linked: bool,
    trial_question: String,
    detach_question: String,
    /// Where `{target}` is the server written.
    move_question: String,
}

fn plan_tone(plan: &str) -> &'static str {
    match plan {
        CUSTOM => "warning",
        "ULTIMATE" | "PRO" => "primary",
        "PLUS" => "info",
        _ => "neutral",
    }
}

impl Row {
    pub(super) fn of(server: &Server, trial_days: i64) -> Self {
        let is_subscribed = server.stripe_subscription_id.is_some();
        let access = match server.access_type.as_str() {
            "TRIAL" => "cns_access_trial",
            "SUBSCRIPTION" => "cns_access_subscription",
            _ => "cns_access_permanent",
        };
        let name = server.name.clone();
        let until = server.access_expires_at.as_ref();
        Self {
            name: name.unwrap_or_else(|| text("cns_bil_absent")),
            is_present: server.present,
            is_idle: server.is_idle(),
            tone: plan_tone(&server.plan),
            states: if is_subscribed {
                format!("{} {WITH_STRIPE}", server.plan)
            } else {
                server.plan.clone()
            },
            plan: server.plan.clone(),
            access: text(access),
            until: until.map(|date| DatedText::of("cns_bil_until", instant(date))),
            subscription: is_subscribed.then(|| Subscription {
                status: server
                    .stripe_subscription_status
                    .clone()
                    .unwrap_or_else(|| text("cns_bil_active")),
                tone: if server.stripe_cancel_at_period_end {
                    "warning"
                } else {
                    "success"
                },
            }),
            trial: server.trial(trial_days),
            opens: format!("{PATH}{}", query_of(&[("open", &server.id)])),
            id: server.id.clone(),
        }
    }
}

impl Panel {
    pub(super) fn of(server: &Server, answer: &Answer) -> Self {
        let name = [("name", server.said())];
        let is_subscribed = server.stripe_subscription_id.is_some();
        let leads_to = text(if is_subscribed {
            "cns_bil_change_stripe"
        } else {
            "cns_bil_change_now"
        });
        let question = text_with("cns_bil_change_question", &name);
        Self {
            id: server.id.clone(),
            name: server.said().to_string(),
            is_present: server.present,
            plan: server.plan.clone(),
            tone: plan_tone(&server.plan),
            plans: answer.plans.clone(),
            apply: text("cns_bil_apply"),
            change_question: format!("{question}\n{leads_to}"),
            facts: server.facts(answer.trial_days),
            has_stripe: answer.enabled,
            is_subscribed,
            has_trial: server.trial.is_some(),
            is_linked: is_subscribed || server.stripe_customer_id.is_some(),
            trial_question: text_with("cns_bil_trial_question", &name),
            detach_question: text_with("cns_bil_detach_question", &name),
            move_question: text_with("cns_bil_move_question", &name),
        }
    }
}
