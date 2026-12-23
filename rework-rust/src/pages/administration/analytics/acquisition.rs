//! `/admin/analytics`: from a visit of the site to a first payment, and where
//! the setup of a server stops.
use std::collections::BTreeMap;

use runique::prelude::*;

use super::{
    Picked, or_note,
    wording::{Line, count_of, drawn, exact_percent, largest_first, moved},
};
use crate::{
    administration::analytics::{funnel, setup_funnel},
    pages::{
        administration::{
            figures::{NOTHING, StillFigure},
            visit::Visit,
        },
        dashboard::shared::{
            route_answers::read_long_answer_or_say,
            translated_texts::{duration, number, text, text_with},
        },
    },
};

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

/// What `/api/admin/analytics/funnel` answers.
#[derive(Deserialize)]
struct Funnel {
    steps: Vec<Step>,
    sources: BTreeMap<String, Source>,
    contents: BTreeMap<String, Button>,
    comparison: Option<Before>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Step {
    step: String,
    label: String,
    count: i64,
    conversion_from_prev: f64,
    conversion_from_first: f64,
    median_duration_seconds: Option<i64>,
}

/// The same steps, the period before.
#[derive(Deserialize)]
struct Before {
    steps: Vec<Step>,
}

#[derive(Deserialize)]
struct Source {
    visits: i64,
    joins: i64,
    paid: i64,
}

/// A button of the site that invites the bot.
#[derive(Deserialize)]
struct Button {
    clicks: i64,
    joins: i64,
    paid: i64,
}

/// What `/api/admin/analytics/funnel/onboarding` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Setups {
    total_started: i64,
    total_completed: i64,
    completion_rate: f64,
    median_duration_seconds: Option<i64>,
    step_drop_offs: Vec<DropOff>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DropOff {
    step: String,
    count: i64,
    drop_off_rate: f64,
}

/// What `pages/administration/analytics/acquisition.html` shows.
#[derive(Serialize)]
struct Acquisition {
    funnel: Option<FunnelShown>,
    setup: Option<SetupShown>,
}

#[derive(Serialize)]
struct FunnelShown {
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
struct SetupShown {
    figures: Vec<Said>,
    drops: Vec<Line>,
}

#[derive(Serialize)]
struct Said {
    label: String,
    value: String,
}

pub(super) async fn show(visit: Visit, picked: &Picked) -> Response {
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
fn brought(joins: i64, paid: i64) -> String {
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

impl Step {
    /// In the language of the page; as it came for one added since.
    fn name(&self) -> String {
        STEPS
            .iter()
            .find(|(step, _)| *step == self.step)
            .map_or_else(|| self.label.clone(), |(_, name)| text(name))
    }

    fn line(&self, at: usize) -> Line {
        let of_previous = (at > 0).then(|| {
            let share = exact_percent(self.conversion_from_prev);
            text_with("cns_an_acq_of_previous", &[("share", &share)])
        });
        let median = self
            .median_duration_seconds
            .map(|seconds| text_with("cns_an_acq_median", &[("time", &duration(seconds as f64))]));
        let said: Vec<String> = of_previous.into_iter().chain(median).collect();
        Line::count(self.name(), self.count).sub(said.join(" · "))
    }
}

impl Button {
    fn is_idle(&self) -> bool {
        self.clicks == 0 && self.joins == 0 && self.paid == 0
    }
}

impl FunnelShown {
    fn of(funnel: &Funnel, setups: Option<&Setups>, picked: &Picked) -> Self {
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
                Line::count(name.clone(), button.clicks).sub(brought(button.joins, button.paid))
            });
        let sources = funnel.sources.iter().map(|(name, source)| {
            Line::count(capitalized(name), source.visits).sub(brought(source.joins, source.paid))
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
    fn of(setups: &Setups) -> Self {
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
