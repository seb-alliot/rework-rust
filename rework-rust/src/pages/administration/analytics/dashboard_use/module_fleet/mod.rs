//! `/admin/analytics/modules`: how many servers turned each module on, how many
//! use it and how well it runs, as `admin/analytics/ModulesTab.svelte`.
mod bot_answers;
mod page_content;

use runique::prelude::*;

use crate::{
    analytics::{Picked, or_note},
    layout::{searched_list::ListTools, visit::Visit},
};
use bot_answers::{Fleet, Module, Usage};
use kotbo_administration::analytics::{dashboard_usage, module_fleet};
use page_content::{ModulesShown, Read, Row};
use pages_core::dashboard::shared::{
    answers::route_answers::{read_long_answer, read_long_answer_or_say},
    writing::translated_texts::{number, text_with},
};

const TEMPLATE: &str = "pages/administration/analytics/modules.html";

const MOST_USED: usize = 15;

const MOST_IDLE: usize = 12;

/// From there on, a module fails too often, in percents of its runs.
const TOO_MANY_ERRORS: f64 = 5.0;

/// Under it, the usage of a module is steady.
const SMALLEST_TREND: f64 = 0.5;

const TEXTS: &[&str] = &[
    "anx_delta_vs_previous",
    "cns_act_too_short",
    "cns_an_mod_by_day_about",
    "cns_an_mod_col",
    "cns_an_mod_col_on",
    "cns_an_mod_col_trend",
    "cns_an_mod_col_usage",
    "cns_an_mod_col_used",
    "cns_an_mod_col_users",
    "cns_an_mod_col_views",
    "cns_an_mod_figures",
    "cns_an_mod_idle",
    "cns_an_mod_idle_about",
    "cns_an_mod_idle_none",
    "cns_an_mod_most",
    "cns_an_mod_most_about",
    "cns_an_mod_most_none",
    "cns_an_mod_none",
    "cns_an_mod_none_about",
    "cns_an_mod_note",
    "cns_an_mod_on",
    "cns_an_mod_on_about",
    "cns_an_mod_on_none",
    "cns_an_use_col_errors",
    "cns_an_use_col_latency",
    "cns_drawing_label",
];

pub(crate) async fn show(visit: Visit, picked: &Picked) -> Response {
    // Each module comes with its usage of the period before, compared or not.
    let asks = || {
        let mut asks = picked.asks();
        asks.remove("compare");
        Query(asks)
    };
    let (fleet, usage) = tokio::join!(
        read_long_answer_or_say::<Fleet>(module_fleet::read(visit.engine(), visit.admin(), asks())),
        // They only add a column: the page shows without them.
        read_long_answer::<Usage>(dashboard_usage::read(visit.engine(), visit.admin(), asks())),
    );
    let mut failure = None;
    let fleet = or_note(fleet, &mut failure);
    let features = usage.map(|usage| usage.features).unwrap_or_default();
    let views: HashMap<&str, i64> = features
        .iter()
        .map(|feature| (feature.feature.as_str(), feature.views))
        .collect();
    let modules = fleet.as_ref().map_or(&[][..], |fleet| &fleet.modules);
    let shown = ModulesShown {
        tools: tools(modules),
        rows: modules
            .iter()
            .map(|module| Row::of(module, views.get(module.module.as_str()).copied()))
            .collect(),
        read: fleet.as_ref().map(|fleet| Read::of(fleet, picked)),
    };
    picked.send(visit, TEMPLATE, TEXTS, failure, shown).await
}

fn tools(modules: &[Module]) -> ListTools {
    let having = |is_so: fn(&Module) -> bool| modules.iter().filter(|one| is_so(one)).count();
    ListTools::of(
        "mc_search_placeholder",
        ("cns_an_modules_one", "cns_an_modules_many"),
        &[
            ("", "cns_filter_all", modules.len()),
            ("used", "cns_an_mod_pick_used", having(Module::is_used)),
            ("idle", "cns_an_mod_pick_idle", having(Module::is_idle)),
            (
                "errors",
                "cns_an_mod_pick_errors",
                having(Module::has_errors),
            ),
        ],
    )
}

fn milliseconds_text(value: i64) -> String {
    text_with("cns_ms", &[("n", &number(value))])
}
