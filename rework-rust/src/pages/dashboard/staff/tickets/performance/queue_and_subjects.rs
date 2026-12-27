//! The queue as it is now, and what the tickets are about.
use std::borrow::Cow;

use runique::prelude::*;

use super::{bot_answers::Stats, in_minutes};
use tools::{
    figures::measures::Figure,
    writing::translated_texts::{number, percent, text, text_with},
};

/// The shortest bar of a member, out of 100.
pub(super) const SHORTEST_BAR: f64 = 2.0;

#[derive(Serialize)]
pub(super) struct Todo {
    pub(super) text: String,
    pub(super) queue: String,
}

/// As `components/analytics/bar_list.html` takes it.
#[derive(Serialize)]
pub(super) struct Bar<'a> {
    pub(super) label: Cow<'a, str>,
    sub: Option<String>,
    value_label: String,
    percent: f64,
    pub(super) color: Option<&'static str>,
}

/// The queue now, without a curve.
pub(super) fn live(stats: &Stats) -> Vec<Figure> {
    let (sla, backlog) = (&stats.sla, &stats.backlog);
    let met = |share: Option<f64>| share.map_or_else(|| "—".to_string(), |share| percent(share, 1));
    let count = |label, value: i64| Figure::new(label, number(value));
    vec![
        Figure::new(
            "th_kpi_sla",
            if sla.configured {
                met(sla.first_response_met.or(sla.resolution_met))
            } else {
                "—".to_string()
            },
        )
        .hint(if sla.configured {
            text_with(
                "th_kpi_sla_hint",
                &[
                    ("first", &met(sla.first_response_met)),
                    ("resolution", &met(sla.resolution_met)),
                ],
            )
        } else {
            text("th_kpi_sla_none")
        }),
        count("th_kpi_backlog", backlog.active),
        count("th_view_unassigned", backlog.unassigned),
        count("th_view_waiting", backlog.waiting_staff),
        count("th_view_breached", backlog.breached),
        count("th_kpi_unanswered", stats.unanswered.tickets).hint(text_with(
            "th_kpi_unanswered_hint",
            &[("count", &stats.unanswered.reminders.to_string())],
        )),
        Figure::new(
            "th_kpi_oldest",
            in_minutes(
                backlog
                    .oldest_active_at
                    .map(|oldest| (Utc::now() - oldest).num_seconds() as f64 / 60.0),
            ),
        ),
    ]
}

/// A bar each, against the longest.
pub(super) fn bars<'a>(
    items: impl Iterator<Item = (Cow<'a, str>, Option<String>, i64)>,
    color: Option<&'static str>,
) -> Vec<Bar<'a>> {
    let items: Vec<_> = items.collect();
    let most = items.iter().map(|(.., count)| *count).max();
    let most = most.unwrap_or_default().max(1) as f64;
    items
        .into_iter()
        .map(|(label, sub, count)| Bar {
            label,
            sub,
            value_label: number(count),
            percent: (count as f64 / most * 100.0).max(1.5),
            color,
        })
        .collect()
}
