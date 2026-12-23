//! `/admin/billing`: the plan, the Stripe subscription and the free trial of
//! every server, as `admin/Billing.svelte`. `?open=` shows one beside the list,
//! with what is done to it.
use runique::prelude::*;
use std::collections::HashMap;

use super::{
    console::Console,
    figures::{Bars, Fact, NOTHING, Ranked, StillFigure, ZONE},
    searched_list::ListTools,
    visit::Visit,
};
use crate::pages::dashboard::shared::{
    local_dates::{DatedText, LocalDate, Written},
    page_links::query_of,
    translated_texts::{Texts, number, text, text_with, texts},
};

const TEMPLATE: &str = "pages/administration/billing.html";
const PATH: &str = "/admin/billing";
const API: &str = "/api/admin/billing";
const CUSTOM: &str = "CUSTOM";
/// The state of the servers with a subscription, beside those of the plans.
const WITH_STRIPE: &str = "stripe";

const TEXTS: &[&str] = &[
    "abil_transfer_invalid_guild",
    "cns_actions",
    "cns_bil_access",
    "cns_bil_change",
    "cns_bil_change_yes",
    "cns_bil_detach",
    "cns_bil_detach_none",
    "cns_bil_detach_yes",
    "cns_bil_figures",
    "cns_bil_gone",
    "cns_bil_gone_about",
    "cns_bil_gone_hide",
    "cns_bil_manage",
    "cns_bil_move",
    "cns_bil_move_ph",
    "cns_bil_move_to",
    "cns_bil_move_yes",
    "cns_bil_new_plan",
    "cns_bil_no_stripe",
    "cns_bil_none",
    "cns_bil_none_about",
    "cns_bil_plans",
    "cns_bil_plans_about",
    "cns_bil_reason",
    "cns_bil_reason_ph",
    "cns_bil_resync",
    "cns_bil_resync_none",
    "cns_bil_resync_off",
    "cns_bil_same_plan",
    "cns_bil_sheet",
    "cns_bil_stripe",
    "cns_bil_stripe_title",
    "cns_bil_trial",
    "cns_bil_trial_none",
    "cns_bil_trial_reset",
    "cns_col_plan",
    "cns_col_server",
    "cns_refresh",
    "common_close",
];

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    /// The server shown beside the list.
    open: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Answer {
    /// Stripe is set up.
    enabled: bool,
    plans: Vec<Plan>,
    counts: HashMap<String, usize>,
    /// How long a free trial lasts, in days.
    trial_days: i64,
    subscriptions: usize,
    trials: usize,
    guilds: Vec<Server>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Plan {
    key: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Server {
    id: String,
    name: Option<String>,
    /// The bot is on it.
    present: bool,
    plan: String,
    access_type: String,
    access_expires_at: Option<DateTime<Utc>>,
    stripe_customer_id: Option<String>,
    stripe_subscription_id: Option<String>,
    stripe_subscription_status: Option<String>,
    stripe_current_period_end: Option<DateTime<Utc>>,
    stripe_cancel_at_period_end: bool,
    trial: Option<Trial>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trial {
    discord_user_id: String,
    /// Or only held by a payment left before its end.
    consumed: bool,
}

/// What `pages/administration/billing.html` shows.
#[derive(Serialize)]
struct Billing {
    failure: Option<String>,
    has_stripe: bool,
    figures: Vec<StillFigure>,
    plans: Option<Bars>,
    tools: ListTools,
    /// Shows the servers left out.
    gone: String,
    rows: Vec<Row>,
    panel: Option<Panel>,
    text: Texts,
}

#[derive(Serialize)]
struct Row {
    id: String,
    name: String,
    is_present: bool,
    /// Left by the bot, without a subscription.
    is_idle: bool,
    plan: String,
    tone: &'static str,
    states: String,
    access: String,
    until: Option<DatedText>,
    subscription: Option<Subscription>,
    trial: String,
    opens: String,
}

#[derive(Serialize)]
struct Subscription {
    status: String,
    tone: &'static str,
}

/// A server opened beside the list.
#[derive(Serialize)]
struct Panel {
    id: String,
    name: String,
    is_present: bool,
    plan: String,
    tone: &'static str,
    plans: Vec<Plan>,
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

pub async fn billing(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let (mut answer, failure) = match visit.ask_bot_or_say::<Answer>(API).await {
        Ok(answer) => (answer, None),
        Err(why) => (Answer::default(), Some(why)),
    };
    answer
        .guilds
        .sort_by_cached_key(|server| server.said().to_lowercase());
    let console = Console::of(&visit.session, PATH).described(text("cns_bil_desc"));
    let opened = answer.guilds.iter().find(|server| server.id == asked.open);
    let idle = answer.guilds.iter().filter(|server| server.is_idle());
    let page = Billing {
        has_stripe: answer.enabled || failure.is_some(),
        figures: vec![
            StillFigure::count("cns_bil_servers", answer.guilds.len()),
            StillFigure::count("cns_bil_subscriptions", answer.subscriptions),
            StillFigure::count("cns_bil_trials", answer.trials),
            StillFigure::count("cns_bil_custom", answer.count_of(CUSTOM)),
        ],
        plans: (!answer.plans.is_empty()).then(|| answer.bars()),
        tools: answer.tools(),
        gone: text_with("cns_bil_gone_show", &[("n", &number(idle.count() as i64))]),
        panel: opened.map(|server| Panel::of(server, &answer)),
        rows: answer
            .guilds
            .iter()
            .map(|server| Row::of(server, answer.trial_days))
            .collect(),
        failure,
        text: texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "billing", &page).await
}

fn plan_tone(plan: &str) -> &'static str {
    match plan {
        CUSTOM => "warning",
        "ULTIMATE" | "PRO" => "primary",
        "PLUS" => "info",
        _ => "neutral",
    }
}

fn instant(date: &DateTime<Utc>) -> LocalDate {
    LocalDate::of(date, Written::DayAndTime, &ZONE)
}

impl Answer {
    fn count_of(&self, plan: &str) -> usize {
        self.counts.get(plan).copied().unwrap_or_default()
    }

    fn bars(&self) -> Bars {
        let plans = self.plans.iter().map(|plan| {
            let label = format!("{} ({})", plan.name, plan.key);
            Ranked::new(label, self.count_of(&plan.key) as f64)
        });
        Bars::of(plans.collect(), "cns_bil_none")
    }

    fn tools(&self) -> ListTools {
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
    fn said(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id)
    }

    fn is_idle(&self) -> bool {
        !self.present && self.stripe_subscription_id.is_none()
    }

    /// `Consommé (1539…)`.
    fn trial(&self, days: i64) -> String {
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

    fn facts(&self, trial_days: i64) -> Vec<Fact> {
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

impl Row {
    fn of(server: &Server, trial_days: i64) -> Self {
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
    fn of(server: &Server, answer: &Answer) -> Self {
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
