//! `/admin/analytics/revenue`: what the servers pay each month, what moved it,
//! and the last invoices.
mod bot_answers;
mod measures;

use runique::prelude::*;

use crate::{
    analytics::{
        Picked, or_note,
        wording::{Line, count_of, drawn, largest_first},
    },
    layout::visit::Visit,
    servers::server_sheet::overview::Card,
};
use bot_answers::{Invoice, Paying, Revenue};
use kotbo_administration::analytics::revenue;
use measures::{cards, metrics};
use pages_core::dashboard::shared::{
    answers::route_answers::read_long_answer_or_say,
    figures::measures::MetricTab,
    writing::{local_dates::LocalDate, translated_texts::text},
};

const TEMPLATE: &str = "pages/administration/analytics/revenue.html";

const PAYING: &str = "paying";

/// The curves, by what they are of, and the title of each.
pub(crate) const CURVES: [(&str, &str); 3] = [
    ("mrr", "cns_an_rev_mrr_title"),
    ("collected", "cns_an_rev_collected_title"),
    (PAYING, "cns_an_rev_paying_title"),
];

const YEARLY: &str = "year";

/// The shortest bar still seen, in percents.
const SHORTEST: f64 = 4.0;

const TEXTS: &[&str] = &[
    "anx_delta_vs_previous",
    "cns_act_too_short",
    "cns_an_rev_col_amount",
    "cns_an_rev_col_date",
    "cns_an_rev_col_rhythm",
    "cns_an_rev_col_status",
    "cns_an_rev_curve_hint",
    "cns_an_rev_drawing",
    "cns_an_rev_figures",
    "cns_an_rev_invoices_none",
    "cns_an_rev_invoices_none_about",
    "cns_an_rev_moves",
    "cns_an_rev_moves_about",
    "cns_an_rev_plans",
    "cns_an_rev_plans_none",
    "cns_an_rev_rhythms",
    "cns_an_rev_rhythms_about",
    "cns_an_rev_unknown",
    "cns_col_plan",
    "cns_col_server",
];

/// What `pages/administration/analytics/revenue.html` shows.
#[derive(Serialize)]
struct RevenueShown {
    metrics: Vec<MetricTab>,
    /// None without a day counted.
    cards: Vec<Card>,
    moves: Vec<Move>,
    plans: Vec<Line>,
    rhythms: Vec<Line>,
    invoices: Vec<InvoiceShown>,
}

/// A step from the starting amount to the final one.
#[derive(Serialize)]
struct Move {
    label: String,
    value: String,
    /// `gain`, `loss`, `start` or `end`.
    kind: &'static str,
    width: f64,
}

#[derive(Serialize)]
struct InvoiceShown {
    date: LocalDate,
    guild_id: Option<String>,
    plan: String,
    rhythm: String,
    amount: String,
    status: String,
}

pub(crate) async fn show(visit: Visit, picked: &Picked) -> Response {
    let answer = revenue::read(visit.engine(), visit.admin(), Query(picked.asks()));
    let mut failure = None;
    let revenue = or_note(
        read_long_answer_or_say::<Revenue>(answer).await,
        &mut failure,
    );
    let shown = revenue.map(|revenue| RevenueShown::of(revenue, picked));
    picked.send(visit, TEMPLATE, TEXTS, failure, shown).await
}

impl RevenueShown {
    fn of(revenue: Revenue, picked: &Picked) -> Self {
        let plans = revenue
            .by_plan
            .iter()
            .map(|(plan, paying)| paying.line(plan.clone(), count_of(paying.count, "cns_result")));
        let rhythm = |label: &str, paying: &Paying| {
            let subscriptions = count_of(paying.count, "cns_subscription");
            paying.line(text(label), subscriptions)
        };
        Self {
            metrics: metrics(&revenue, picked),
            cards: cards(&revenue.series, picked),
            moves: revenue.waterfall.shown(),
            plans: drawn(largest_first(plans.collect())),
            rhythms: drawn(vec![
                rhythm("cns_an_rev_monthly", &revenue.by_interval.month),
                rhythm("cns_an_rev_yearly", &revenue.by_interval.year),
            ]),
            invoices: revenue
                .recent_invoices
                .into_iter()
                .map(Invoice::shown)
                .collect(),
        }
    }
}
