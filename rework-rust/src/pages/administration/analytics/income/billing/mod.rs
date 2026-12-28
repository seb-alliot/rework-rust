//! `/admin/billing`: the plan, the Stripe subscription and the free trial of
//! every server, as `admin/Billing.svelte`. `?open=` shows one beside the list,
//! with what is done to it.
mod bot_answers;
mod page_content;
mod writes;

use runique::prelude::*;

use administration_frame::{
    console::Console,
    figures::{StillFigure, ZONE},
    visit::Visit,
};
use bot_answers::Answer;
use page_content::{Billing, Panel, Row};
use tools::writing::{
    kept_texts::kept_texts,
    local_dates::{LocalDate, Written},
    translated_texts::{number, text, text_with},
};

pub use writes::{detach, give_trial_back, move_subscription, resync, set_plan};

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
        text: kept_texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "billing", &page).await
}

fn instant(date: &DateTime<Utc>) -> LocalDate {
    LocalDate::of(date, Written::DayAndTime, &ZONE)
}
