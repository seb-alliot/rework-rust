//! `/admin/analytics/retention`: who may leave, who is still there month after
//! month, and the modules of those who pay.
use runique::prelude::*;

use crate::{
    analytics::{
        Picked,
        names::module_name,
        or_note,
        wording::{Line, drawn, drawn_against, euros, exact_percent},
    },
    layout::{figures::StillFigure, visit::Visit},
};
use kotbo_administration::analytics::{cohorts, module_conversion, risks};
use pages_core::dashboard::shared::{
    answers::route_answers::read_long_answer_or_say,
    writing::translated_texts::{number, text, text_with},
};

const TEMPLATE: &str = "pages/administration/analytics/retention.html";
/// A cohort is followed from its own month to the same one a year later.
const MONTHS: usize = 13;
const MOST_MODULES: usize = 10;
/// The color of a cell without anyone left, and what a percent adds to it.
const PALEST: f64 = 8.0;
const SHADE: f64 = 0.92;
/// From there on, the color is dark enough for a light text.
const STRONG: f64 = 60.0;

const TEXTS: &[&str] = &[
    "cns_an_ret_adopted",
    "cns_an_ret_adopted_about",
    "cns_an_ret_adopted_none",
    "cns_an_ret_arrived",
    "cns_an_ret_cohorts",
    "cns_an_ret_cohorts_about",
    "cns_an_ret_cohorts_none",
    "cns_an_ret_cohorts_none_about",
    "cns_an_ret_dropped",
    "cns_an_ret_dropped_about",
    "cns_an_ret_dropped_none",
    "cns_an_ret_risks",
    "cns_an_ret_unit",
    "cns_space_servers",
];

/// What `/api/admin/analytics/risks` answers.
#[derive(Deserialize)]
struct Risks {
    summary: Summary,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    inactive_paying_count: i64,
    declining_usage_count: i64,
    #[serde(rename = "expiringTrials48hCount")]
    expiring_trials: i64,
    at_risk_mrr_cents: i64,
}

/// What `/api/admin/analytics/revenue/cohorts` answers.
#[derive(Deserialize)]
struct Cohorts {
    cohorts: Vec<Cohort>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cohort {
    cohort_month: String,
    initial_guilds: i64,
    /// From its own month on.
    periods: Vec<Left>,
}

/// What is left of a cohort a month.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Left {
    /// `None` for a month still to come, whose `retentionRate` is 0.
    retained_pct: Option<f64>,
}

/// What `/api/admin/analytics/modules` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Modules {
    module_adoption: Vec<Adopted>,
    churn_drop_off_modules: Vec<Dropped>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Adopted {
    module: String,
    free_adoption_rate: f64,
    paid_adoption_rate: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dropped {
    module: String,
    drop_off_count: i64,
}

/// What `pages/administration/analytics/retention.html` shows; each part is
/// `None` when it couldn't be read.
#[derive(Serialize)]
struct Retention {
    risks: Option<Vec<StillFigure>>,
    cohorts: Option<CohortTable>,
    modules: Option<ModulesShown>,
}

#[derive(Serialize)]
struct CohortTable {
    /// `M0`, `M1`…
    months: Vec<String>,
    rows: Vec<CohortRow>,
}

#[derive(Serialize)]
struct CohortRow {
    month: String,
    servers: String,
    cells: Vec<Cell>,
}

#[derive(Default, Serialize)]
struct Cell {
    /// Empty for a month still to come.
    text: String,
    /// How much color it takes, in percents.
    strength: f64,
    is_strong: bool,
}

#[derive(Serialize)]
struct ModulesShown {
    adopted: Vec<Line>,
    dropped: Vec<Line>,
}

pub(crate) async fn show(visit: Visit, picked: &Picked) -> Response {
    let (risks, cohorts, modules) = tokio::join!(
        read_long_answer_or_say::<Risks>(risks::read(visit.engine(), visit.admin())),
        read_long_answer_or_say::<Cohorts>(cohorts::read(visit.engine(), visit.admin())),
        read_long_answer_or_say::<Modules>(module_conversion::read(visit.engine(), visit.admin())),
    );
    let mut failure = None;
    let shown = Retention {
        risks: or_note(risks, &mut failure).map(|risks| risks.summary.figures()),
        cohorts: or_note(cohorts, &mut failure).map(|answer| CohortTable::of(&answer.cohorts)),
        modules: or_note(modules, &mut failure).map(|modules| ModulesShown::of(&modules)),
    };
    picked.send(visit, TEMPLATE, TEXTS, failure, shown).await
}

impl Summary {
    fn figures(&self) -> Vec<StillFigure> {
        let figure =
            |label: &str, value: String, hint| StillFigure::of(label, value).hint(Some(text(hint)));
        vec![
            figure(
                "cns_an_ret_idle",
                number(self.inactive_paying_count),
                "cns_an_ret_idle_hint",
            ),
            figure(
                "cns_an_ret_halved",
                number(self.declining_usage_count),
                "cns_an_ret_halved_hint",
            ),
            figure(
                "cns_an_ret_trials",
                number(self.expiring_trials),
                "cns_an_ret_trials_hint",
            ),
            figure(
                "cns_an_ret_at_stake",
                euros(self.at_risk_mrr_cents),
                "cns_an_ret_at_stake_hint",
            ),
        ]
    }
}

impl CohortTable {
    fn of(cohorts: &[Cohort]) -> Self {
        Self {
            months: (0..MONTHS).map(|month| format!("M{month}")).collect(),
            rows: cohorts
                .iter()
                .map(|cohort| CohortRow {
                    month: cohort.cohort_month.clone(),
                    servers: number(cohort.initial_guilds),
                    cells: (0..MONTHS)
                        .map(|month| cohort.periods.get(month).and_then(|left| left.retained_pct))
                        .map(|share| share.map(Cell::of).unwrap_or_default())
                        .collect(),
                })
                .collect(),
        }
    }
}

impl Cell {
    fn of(share: f64) -> Self {
        Self {
            text: number(share.round() as i64),
            strength: (PALEST + share * SHADE).round(),
            is_strong: share >= STRONG,
        }
    }
}

impl ModulesShown {
    fn of(modules: &Modules) -> Self {
        let adopted = modules.module_adoption.iter().take(MOST_MODULES);
        let adopted = adopted.map(|module| {
            let share = exact_percent(module.free_adoption_rate);
            Line::new(
                module_name(&module.module),
                module.paid_adoption_rate,
                exact_percent(module.paid_adoption_rate),
            )
            .sub(text_with("cns_an_ret_free", &[("share", &share)]))
        });
        let dropped = modules
            .churn_drop_off_modules
            .iter()
            .map(|module| Line::count(module_name(&module.module), module.drop_off_count));
        Self {
            adopted: drawn_against(adopted.collect(), 100.0),
            dropped: drawn(dropped.collect()),
        }
    }
}
