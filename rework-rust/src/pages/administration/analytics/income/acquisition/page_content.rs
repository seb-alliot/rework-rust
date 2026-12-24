//! What the page shows of what is asked.
use runique::prelude::*;

use super::{
    JOINED, PAID, STEPS,
    bot_answers::{Funnel, Setups, Step},
    capitalized, installs_and_customers,
};
use crate::{
    analytics::{
        Picked,
        wording::{Line, drawn, exact_percent, largest_first, moved},
    },
    layout::figures::{NOTHING, StillFigure},
};
use pages_core::dashboard::shared::writing::translated_texts::{duration, number, text, text_with};

/// What `pages/administration/analytics/acquisition.html` shows.
#[derive(Serialize)]
pub(super) struct Acquisition {
    pub(super) funnel: Option<FunnelShown>,
    pub(super) setup: Option<SetupShown>,
}

#[derive(Serialize)]
pub(super) struct FunnelShown {
    figures: Vec<StillFigure>,
    steps: Vec<Line>,
    sources: Vec<Line>,
    buttons: Vec<Line>,
    /// Shows those nobody used, or hides them again.
    idle: Option<IdleLink>,
}

#[derive(Serialize)]
struct IdleLink {
    label: String,
    href: String,
    is_on: bool,
}

#[derive(Serialize)]
pub(super) struct SetupShown {
    figures: Vec<Said>,
    drops: Vec<Line>,
}

#[derive(Serialize)]
struct Said {
    label: String,
    value: String,
}

impl FunnelShown {
    pub(super) fn of(funnel: &Funnel, setups: Option<&Setups>, picked: &Picked) -> Self {
        let idle = funnel
            .contents
            .values()
            .filter(|button| button.is_idle())
            .count();
        let buttons = funnel
            .contents
            .iter()
            .filter(|(_, button)| picked.shows_idle || !button.is_idle())
            .map(|(name, button)| {
                Line::count(name.clone(), button.clicks)
                    .sub(installs_and_customers(button.joins, button.paid))
            });
        let sources = funnel.sources.iter().map(|(name, source)| {
            Line::count(capitalized(name), source.visits)
                .sub(installs_and_customers(source.joins, source.paid))
        });
        let steps = funnel.steps.iter().enumerate();
        Self {
            figures: figures(funnel, setups),
            steps: drawn(steps.map(|(at, step)| step.line(at)).collect()),
            sources: drawn(largest_first(sources.collect())),
            buttons: drawn(largest_first(buttons.collect())),
            idle: (idle > 0).then(|| IdleLink {
                label: if picked.shows_idle {
                    text("cns_an_acq_idle_hide")
                } else {
                    text_with("cns_an_acq_idle_show", &[("n", &number(idle as i64))])
                },
                href: Picked {
                    shows_idle: !picked.shows_idle,
                    ..picked.clone()
                }
                .link(),
                is_on: picked.shows_idle,
            }),
        }
    }
}

fn figures(funnel: &Funnel, setups: Option<&Setups>) -> Vec<StillFigure> {
    let named = |steps: &[Step], name: &str| {
        let step = steps.iter().find(|step| step.step == name);
        step.map_or((0, 0.0), |step| (step.count, step.conversion_from_first))
    };
    let of = |label: &str, name: &str, hint: Option<String>| {
        let (count, share) = named(&funnel.steps, name);
        let before = funnel.comparison.as_ref();
        let before = before.map(|before| named(&before.steps, name).0);
        let share = exact_percent(share);
        let hint = hint.unwrap_or_else(|| text_with("cns_an_acq_of_visits", &[("share", &share)]));
        StillFigure::of(label, number(count))
            .hint(Some(hint))
            .changed(moved(count, before))
    };
    let set_up = match setups {
        Some(setups) => {
            let share = exact_percent(setups.completion_rate);
            StillFigure::of("cns_an_acq_setups", number(setups.total_completed)).hint(Some(
                text_with("cns_an_acq_of_started", &[("share", &share)]),
            ))
        }
        None => StillFigure::of("cns_an_acq_setups", NOTHING.to_string()),
    };
    vec![
        of(
            "cns_an_acq_visits",
            STEPS[0].0,
            Some(text("cns_an_acq_visits_hint")),
        ),
        of("cns_an_acq_joins", JOINED, None),
        set_up,
        of("cns_an_acq_paid", PAID, None),
    ]
}

impl SetupShown {
    pub(super) fn of(setups: &Setups) -> Self {
        let said = |label: &str, value: String| Said {
            label: text(label),
            value,
        };
        let length = setups.median_duration_seconds;
        let length = length.map(|seconds| duration(seconds as f64));
        // Every screen is counted: without any stop, there is nothing to rank.
        let has_stops = setups.step_drop_offs.iter().any(|stop| stop.count > 0);
        let stops = setups.step_drop_offs.iter().filter(|_| has_stops);
        Self {
            figures: vec![
                said("cns_an_acq_started", number(setups.total_started)),
                said("cns_an_acq_finished", number(setups.total_completed)),
                said(
                    "cns_an_acq_length",
                    length.unwrap_or_else(|| NOTHING.to_string()),
                ),
            ],
            drops: drawn(
                stops
                    .map(|stop| {
                        let share = exact_percent(stop.drop_off_rate);
                        let said = format!("{} · {share}", number(stop.count));
                        Line::new(stop.step.clone(), stop.count as f64, said)
                    })
                    .collect(),
            ),
        }
    }
}
