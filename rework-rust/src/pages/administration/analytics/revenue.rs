//! `/admin/analytics/revenue`: what the servers pay each month, what moved it,
//! and the last invoices.
use std::collections::BTreeMap;

use runique::prelude::*;

use super::{
    Picked, or_note,
    wording::{Line, count_of, drawn, euros, largest_first, moved, whole_euros},
};
use crate::{
    administration::analytics::revenue,
    pages::{
        administration::{
            figures::day,
            server_sheet::overview::{BLUE, Card, Drawn, GREEN, ORANGE, YELLOW, drawings, whole},
            visit::Visit,
        },
        dashboard::shared::{
            charts::Layer,
            local_dates::LocalDate,
            measures::MetricTab,
            route_answers::read_long_answer_or_say,
            translated_texts::{short_day, text, text_with},
        },
    },
};

const TEMPLATE: &str = "pages/administration/analytics/revenue.html";
const PAYING: &str = "paying";
/// The curves, by what they are of, and the title of each.
pub(super) const CURVES: [(&str, &str); 3] = [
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

/// What `/api/admin/analytics/revenue` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Revenue {
    mrr_cents: i64,
    arr_cents: i64,
    arpa_cents: i64,
    collected_cents: i64,
    paying_guilds: i64,
    series: Vec<Day>,
    waterfall: Moves,
    by_interval: Intervals,
    by_plan: BTreeMap<String, Paying>,
    recent_invoices: Vec<Invoice>,
    comparison: Option<Before>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    date_key: String,
    mrr_cents: i64,
    collected_cents: i64,
    paying_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Moves {
    mrr_start_cents: i64,
    new_cents: i64,
    expansion_cents: i64,
    contraction_cents: i64,
    churn_cents: i64,
    mrr_end_cents: i64,
}

#[derive(Deserialize)]
struct Intervals {
    month: Paying,
    year: Paying,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Paying {
    count: i64,
    mrr_cents: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Invoice {
    guild_id: Option<String>,
    plan: String,
    interval: Option<String>,
    status: String,
    amount_paid_cents: i64,
    paid_at: Option<DateTime<Utc>>,
}

/// What changed since the period before.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Before {
    collected_cents_delta: i64,
}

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

pub(super) async fn show(visit: Visit, picked: &Picked) -> Response {
    let answer = revenue::read(visit.engine(), visit.admin(), Query(picked.asks()));
    let mut failure = None;
    let revenue = or_note(
        read_long_answer_or_say::<Revenue>(answer).await,
        &mut failure,
    );
    let shown = revenue.map(|revenue| RevenueShown::of(revenue, picked));
    picked.send(visit, TEMPLATE, TEXTS, failure, shown).await
}

/// Cents as the curves draw them, in whole euros.
fn rounded(cents: i64) -> f64 {
    (cents as f64 / 100.0).round()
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

fn metrics(revenue: &Revenue, picked: &Picked) -> Vec<MetricTab> {
    let recent = |of: fn(&Day) -> f64| -> Vec<f64> { revenue.series.iter().map(of).collect() };
    let metric = |curve: &'static str,
                  label: &str,
                  color: &'static str,
                  value: i64,
                  recent: Vec<f64>,
                  hint: String| MetricTab {
        hint: Some(hint),
        href: Picked {
            curve,
            ..picked.clone()
        }
        .link(),
        active: curve == picked.curve,
        ..MetricTab::new(text(label), euros(value), &recent, color)
    };
    let collected = revenue.collected_cents;
    let before = revenue.comparison.as_ref();
    let before = before.map(|before| collected - before.collected_cents_delta);
    let moves = &revenue.waterfall;
    let net = euros(moves.mrr_end_cents - moves.mrr_start_cents);
    vec![
        metric(
            CURVES[0].0,
            "cns_an_rev_mrr",
            BLUE,
            revenue.mrr_cents,
            recent(|day| rounded(day.mrr_cents)),
            text_with(
                "cns_an_rev_by_year",
                &[("amount", &euros(revenue.arr_cents))],
            ),
        ),
        MetricTab {
            change: moved(collected, before),
            ..metric(
                CURVES[1].0,
                "cns_an_rev_collected",
                ORANGE,
                collected,
                recent(|day| rounded(day.collected_cents)),
                text("cns_an_rev_collected_hint"),
            )
        },
        metric(
            PAYING,
            "cns_an_rev_by_server",
            GREEN,
            revenue.arpa_cents,
            recent(|day| day.paying_count as f64),
            count_of(revenue.paying_guilds, "cns_an_servers_paying"),
        ),
        // It has no curve: it leads nowhere.
        MetricTab {
            hint: Some(text("cns_an_rev_net_hint")),
            ..MetricTab::new(text("cns_an_rev_net"), net, &[], YELLOW)
        },
    ]
}

fn cards(series: &[Day], picked: &Picked) -> Vec<Card> {
    let names: Vec<String> = series.iter().map(|day| short_day(&day.date_key)).collect();
    CURVES
        .iter()
        .filter(|_| !series.is_empty())
        .map(|(curve, title)| {
            let layers = || {
                let (label, color, of): (_, _, fn(&Day) -> f64) = match *curve {
                    PAYING => ("cns_an_rev_paying_title", GREEN, |day| {
                        day.paying_count as f64
                    }),
                    "collected" => ("cns_an_rev_collected_series", ORANGE, |day| {
                        rounded(day.collected_cents)
                    }),
                    _ => ("cns_an_rev_mrr_series", BLUE, |day| rounded(day.mrr_cents)),
                };
                vec![Layer {
                    label: text(label),
                    color,
                    values: series.iter().map(of).collect(),
                }]
            };
            let written: &dyn Fn(f64) -> String = if *curve == PAYING {
                &whole
            } else {
                &whole_euros
            };
            Card {
                name: curve,
                title: text(title),
                is_shown: *curve == picked.curve,
                drawings: drawings(picked.drawing, |drawing| {
                    Picked {
                        drawing,
                        ..picked.clone()
                    }
                    .link()
                }),
                charts: if series.len() < 2 {
                    Vec::new()
                } else {
                    Drawn::each(&names, layers, written, picked.drawing)
                },
            }
        })
        .collect()
}

impl Moves {
    fn shown(&self) -> Vec<Move> {
        let steps = [
            ("cns_an_rev_start", self.mrr_start_cents, "start"),
            ("cns_an_rev_new", self.new_cents, "gain"),
            ("cns_an_rev_upgrades", self.expansion_cents, "gain"),
            ("cns_an_rev_downgrades", self.contraction_cents, "loss"),
            ("cns_an_rev_cancelled", self.churn_cents, "loss"),
            ("cns_an_rev_end", self.mrr_end_cents, "end"),
        ];
        let most = steps.iter().map(|(_, cents, _)| *cents).fold(1, Ord::max);
        steps
            .into_iter()
            .map(|(label, cents, kind)| Move {
                label: text(label),
                value: match kind {
                    "gain" => format!("+{}", euros(cents)),
                    "loss" => format!("−{}", euros(cents)),
                    _ => euros(cents),
                },
                kind,
                width: (cents.abs() as f64 / most as f64 * 100.0)
                    .round()
                    .clamp(SHORTEST, 100.0),
            })
            .collect()
    }
}

impl Paying {
    fn line(&self, label: String, sub: String) -> Line {
        Line::new(label, self.mrr_cents as f64, euros(self.mrr_cents)).sub(sub)
    }
}

impl Invoice {
    fn shown(self) -> InvoiceShown {
        InvoiceShown {
            date: day(self.paid_at.as_ref()),
            rhythm: text(if self.interval.as_deref() == Some(YEARLY) {
                "cns_an_rev_yearly"
            } else {
                "cns_an_rev_monthly"
            }),
            guild_id: self.guild_id,
            plan: self.plan,
            amount: euros(self.amount_paid_cents),
            status: self.status,
        }
    }
}
