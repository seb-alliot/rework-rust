//! The figures and their curves.
use super::{
    COLORS, CURVES,
    bot_answers::{Day, Totals, Usage},
    share_of,
};
use crate::{
    analytics::{
        Picked,
        wording::{count_of, moved, time_spent},
    },
    layout::figures::NOTHING,
    servers::server_sheet::overview::{Card, Drawn, drawings, whole_number_text},
};
use pages_core::dashboard::shared::{
    figures::{charts::Layer, measures::MetricTab},
    writing::translated_texts::{decimal, number, percent, short_day, text, text_with},
};

/// `120 ms` on average, or a dash.
pub(super) fn average(ms: i64, count: i64) -> String {
    if count <= 0 {
        return NOTHING.to_string();
    }
    let average = (ms as f64 / count as f64).round() as i64;
    text_with("cns_ms", &[("n", &number(average))])
}

pub(super) fn metrics(usage: &Usage, picked: &Picked) -> Vec<MetricTab> {
    let Totals { counts, sessions } = &usage.totals;
    let before = usage.previous_totals.as_ref();
    let hints = [
        Some(text_with(
            "cns_an_use_views_hint",
            &[
                ("servers", &count_of(counts.guilds, "cns_an_servers_active")),
                ("time", &time_spent(counts.time_by_view())),
            ],
        )),
        Some(text("cns_an_use_visitors_hint")),
        (*sessions > 0).then(|| {
            let pages = decimal(counts.views as f64 / *sessions as f64, 1);
            text_with("cns_an_use_sessions_hint", &[("n", &pages)])
        }),
        (counts.views > 0).then(|| {
            let share = percent(share_of(counts.saves, counts.views), 1);
            text_with("cns_an_use_of_views", &[("share", &share)])
        }),
    ];
    let of = |totals: &Totals| {
        let Totals { counts, sessions } = totals;
        [counts.views, counts.visitor_days, *sessions, counts.saves]
    };
    let now = of(&usage.totals);
    let before = before.map(of);
    CURVES
        .iter()
        .zip(COLORS)
        .zip(hints)
        .enumerate()
        .map(|(at, (((curve, label), color), hint))| {
            let recent: Vec<f64> = usage.daily.iter().map(|day| day.count_of(curve)).collect();
            MetricTab {
                change: moved(now[at], before.map(|before| before[at])),
                hint,
                href: Picked {
                    curve,
                    ..picked.clone()
                }
                .link(),
                active: *curve == picked.curve,
                ..MetricTab::new(text(label), number(now[at]), &recent, color)
            }
        })
        .collect()
}

pub(super) fn cards(daily: &[Day], picked: &Picked) -> Vec<Card> {
    let names: Vec<String> = daily.iter().map(|day| short_day(&day.date_key)).collect();
    CURVES
        .iter()
        .zip(COLORS)
        .map(|((curve, title), color)| {
            let layers = || {
                vec![Layer {
                    label: text(title),
                    color,
                    values: daily.iter().map(|day| day.count_of(curve)).collect(),
                }]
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
                charts: if daily.len() < 2 {
                    Vec::new()
                } else {
                    Drawn::each(&names, layers, &whole_number_text, picked.drawing)
                },
            }
        })
        .collect()
}
