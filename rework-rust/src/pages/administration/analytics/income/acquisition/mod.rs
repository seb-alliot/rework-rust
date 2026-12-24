//! `/admin/analytics`: from a visit of the site to a first payment, and where
//! the setup of a server stops.
mod bot_answers;
mod page_content;

use runique::prelude::*;

use crate::{
    analytics::{Picked, or_note, wording::count_of},
    layout::visit::Visit,
};
use bot_answers::{Funnel, Setups};
use kotbo_administration::analytics::{funnel, setup_funnel};
use page_content::{Acquisition, FunnelShown, SetupShown};
use pages_core::dashboard::shared::answers::route_answers::read_long_answer_or_say;

const TEMPLATE: &str = "pages/administration/analytics/acquisition.html";

const JOINED: &str = "bot_joined";

const PAID: &str = "first_payment";

/// The steps, as they are counted, and what each is called.
const STEPS: [(&str, &str); 10] = [
    ("site_visit", "cns_an_step_visited"),
    ("pricing_viewed", "cns_an_step_pricing"),
    ("invite_clicked", "cns_an_step_clicked"),
    ("invite_redirected", "cns_an_step_redirected"),
    (JOINED, "cns_an_step_joined"),
    ("dashboard_first_open", "cns_an_step_opened"),
    ("onboarding_started", "cns_an_step_setup_started"),
    ("onboarding_completed", "cns_an_step_set_up"),
    ("checkout_started", "cns_an_step_checkout"),
    (PAID, "cns_an_step_paid"),
];

const TEXTS: &[&str] = &[
    "anx_delta_vs_previous",
    "cns_an_acq_buttons",
    "cns_an_acq_buttons_about",
    "cns_an_acq_buttons_none",
    "cns_an_acq_drops",
    "cns_an_acq_drops_none",
    "cns_an_acq_figures",
    "cns_an_acq_funnel",
    "cns_an_acq_funnel_about",
    "cns_an_acq_funnel_none",
    "cns_an_acq_setup",
    "cns_an_acq_setup_about",
    "cns_an_acq_sources",
    "cns_an_acq_sources_about",
    "cns_an_acq_sources_none",
];

pub(crate) async fn show(visit: Visit, picked: &Picked) -> Response {
    let asks = || Query(picked.asks());
    let (funnel, setups) = tokio::join!(
        read_long_answer_or_say::<Funnel>(funnel::read(visit.engine(), visit.admin(), asks())),
        read_long_answer_or_say::<Setups>(setup_funnel::read(
            visit.engine(),
            visit.admin(),
            asks()
        )),
    );
    let mut failure = None;
    let funnel = or_note(funnel, &mut failure);
    let setups = or_note(setups, &mut failure);
    let shown = Acquisition {
        funnel: funnel.map(|funnel| FunnelShown::of(&funnel, setups.as_ref(), picked)),
        setup: setups.as_ref().map(SetupShown::of),
    };
    picked.send(visit, TEMPLATE, TEXTS, failure, shown).await
}

/// `5 installations · 2 clients`.
fn installs_and_customers(joins: i64, paid: i64) -> String {
    let joins = count_of(joins, "cns_an_installs");
    format!("{joins} · {}", count_of(paid, "cns_an_customers"))
}

/// `reddit` as `Reddit`.
fn capitalized(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}
