//! The figures and their curves.
use super::{
    CURVES, PAYING,
    bot_answers::{Day, Revenue},
};
use crate::{
    analytics::{
        Picked,
        wording::{count_of, euros, moved, whole_euros},
    },
    servers::server_sheet::overview::{
        BLUE, Card, Drawn, GREEN, ORANGE, YELLOW, drawings, whole_number_text,
    },
};
use pages_core::dashboard::shared::{
    figures::{charts::Layer, measures::MetricTab},
    writing::translated_texts::{short_day, text, text_with},
};

/// Cents as the curves draw them, in whole euros.
fn rounded(cents: i64) -> f64 {
    (cents as f64 / 100.0).round()
}

pub(super) fn metrics(revenue: &Revenue, picked: &Picked) -> Vec<MetricTab> {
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

pub(super) fn cards(series: &[Day], picked: &Picked) -> Vec<Card> {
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
                &whole_number_text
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
