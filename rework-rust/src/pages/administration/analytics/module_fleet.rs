//! `/admin/analytics/modules`: how many servers turned each module on, how many
//! use it and how well it runs, as `admin/analytics/ModulesTab.svelte`.
use runique::prelude::*;

use super::{
    Picked,
    names::{GENERAL, module_name},
    or_note,
    wording::{Line, count_of, drawn, drawn_against, moved},
};
use crate::{
    administration::analytics::{dashboard_usage, module_fleet},
    pages::{
        administration::{
            figures::{NOTHING, StillFigure},
            searched_list::ListTools,
            server_sheet::overview::{BLUE, Card, Drawn, drawings, whole},
            visit::Visit,
        },
        dashboard::shared::{
            charts::Layer,
            route_answers::{read_long_answer, read_long_answer_or_say},
            translated_texts::{number, percent, short_day, text, text_with},
        },
    },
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

/// What `/api/admin/analytics/module-fleet` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fleet {
    total_guilds: i64,
    modules: Vec<Module>,
    daily: Vec<Day>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Module {
    /// Its key, or `core` for the commands of none.
    module: String,
    enabled_guilds: i64,
    activation_rate: f64,
    used_guilds: i64,
    commands: i64,
    api_calls: i64,
    events: i64,
    total_usage: i64,
    previous_usage: i64,
    user_days: i64,
    executions: i64,
    avg_execution_ms: i64,
    max_execution_ms: i64,
    errors: i64,
    error_rate: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    date_key: String,
    usage: i64,
}

/// How many views the pages of each module had in the dashboard.
#[derive(Deserialize)]
struct Usage {
    features: Vec<Feature>,
}

#[derive(Deserialize)]
struct Feature {
    feature: String,
    views: i64,
}

/// What `pages/administration/analytics/modules.html` shows.
#[derive(Serialize)]
struct ModulesShown {
    /// `None` when it couldn't be read.
    read: Option<Read>,
    tools: ListTools,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Read {
    figures: Vec<StillFigure>,
    cards: Vec<Card>,
    most: Vec<Line>,
    on: Vec<Line>,
    idle: Vec<Line>,
}

/// A module, with what the script sorts it by.
#[derive(Serialize)]
struct Row {
    key: String,
    name: String,
    /// `used`, `idle` and `errors`.
    states: String,
    usage: i64,
    on: i64,
    used: i64,
    users: i64,
    latency: i64,
    errors: f64,
    views: i64,
    said: Said,
    has_too_many_errors: bool,
    /// Its badge, or what is said without one.
    trend: Badge,
}

#[derive(Serialize)]
struct Said {
    usage: String,
    /// What it is made of.
    usage_about: String,
    on: String,
    used: String,
    users: String,
    latency: String,
    worst: String,
    errors: String,
    views: String,
}

#[derive(Serialize)]
struct Badge {
    label: String,
    /// Empty for a mere text.
    tone: &'static str,
}

pub(super) async fn show(visit: Visit, picked: &Picked) -> Response {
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

fn ms(value: i64) -> String {
    text_with("cns_ms", &[("n", &number(value))])
}

impl Module {
    fn is_used(&self) -> bool {
        self.total_usage > 0
    }

    /// On somewhere, and used nowhere.
    fn is_idle(&self) -> bool {
        self.enabled_guilds > 0 && self.total_usage == 0
    }

    fn has_errors(&self) -> bool {
        self.errors > 0
    }

    fn is_general(&self) -> bool {
        self.module == GENERAL
    }

    /// How its usage moved, in percents; `None` for what nobody used before.
    fn trend(&self) -> Option<f64> {
        match (self.previous_usage, self.total_usage) {
            (0, 0) => Some(0.0),
            (0, _) => None,
            (before, now) => Some((now - before) as f64 / before as f64 * 100.0),
        }
    }

    /// `+12 %`, `stable` or `nouveau`.
    fn said_trend(&self) -> String {
        match self.trend() {
            None => text("cns_an_mod_new"),
            Some(trend) if trend.abs() < SMALLEST_TREND => text("cns_an_mod_steady"),
            Some(trend) => {
                let sign = if trend > 0.0 { "+" } else { "" };
                format!("{sign}{}", percent(trend, 0))
            }
        }
    }

    fn badge(&self) -> Badge {
        let (label, tone) = match self.trend() {
            Some(_) if self.total_usage == 0 && self.previous_usage == 0 => {
                (NOTHING.to_string(), "")
            }
            None => (text("cns_an_mod_new_badge"), "info"),
            Some(trend) if trend.abs() < SMALLEST_TREND => (self.said_trend(), ""),
            Some(trend) if trend > 0.0 => (self.said_trend(), "success"),
            Some(_) => (self.said_trend(), "warning"),
        };
        Badge { label, tone }
    }

    /// `12 commandes · 3 interactions`.
    fn said_usage(&self) -> String {
        let commands = count_of(self.commands, "cns_an_commands");
        format!(
            "{commands} · {}",
            count_of(self.events, "cns_an_interactions")
        )
    }
}

impl Read {
    fn of(fleet: &Fleet, picked: &Picked) -> Self {
        let modules = &fleet.modules;
        let used = modules.iter().filter(|module| module.is_used());
        let most = used.take(MOST_USED).map(|module| {
            let servers = count_of(module.used_guilds, "cns_result");
            let about = format!(
                "{} · {servers} · {}",
                module.said_usage(),
                module.said_trend()
            );
            Line::count(module_name(&module.module), module.total_usage).sub(about)
        });
        let mut on: Vec<&Module> = modules
            .iter()
            .filter(|module| !module.is_general())
            .collect();
        on.sort_by(|one, other| other.activation_rate.total_cmp(&one.activation_rate));
        let on = on.into_iter().take(MOST_USED).map(|module| {
            let (on, all) = (number(module.enabled_guilds), number(fleet.total_guilds));
            let servers = text_with("cns_an_mod_on_of", &[("n", &on), ("total", &all)]);
            Line::new(
                module_name(&module.module),
                module.activation_rate,
                percent(module.activation_rate, 1),
            )
            .sub(servers)
        });
        let mut idle: Vec<&Module> = modules.iter().filter(|module| module.is_idle()).collect();
        idle.sort_by_key(|module| std::cmp::Reverse(module.enabled_guilds));
        let idle = idle.into_iter().take(MOST_IDLE).map(|module| {
            let servers = count_of(module.enabled_guilds, "cns_result");
            Line::new(
                module_name(&module.module),
                module.enabled_guilds as f64,
                servers,
            )
        });
        Self {
            figures: figures(fleet, picked),
            cards: vec![card(&fleet.daily, picked)],
            most: drawn(most.collect()),
            on: drawn_against(on.collect(), 100.0),
            idle: drawn(idle.collect()),
        }
    }
}

fn figures(fleet: &Fleet, picked: &Picked) -> Vec<StillFigure> {
    let modules = &fleet.modules;
    let sum = |of: fn(&Module) -> i64| -> i64 { modules.iter().map(of).sum() };
    let used = modules.iter().filter(|module| module.is_used()).count();
    let listed = modules.iter().filter(|module| !module.is_general()).count();
    let usage = sum(|module| module.total_usage);
    let before = picked
        .is_compared
        .then(|| sum(|module| module.previous_usage));
    let runs = sum(|module| module.executions);
    let spent = sum(|module| module.avg_execution_ms * module.executions);
    let errors = sum(|module| module.errors);
    let by_run = |total: i64| total as f64 / runs.max(1) as f64;
    let recent: Vec<f64> = fleet.daily.iter().map(|day| day.usage as f64).collect();
    vec![
        StillFigure::of("cns_an_mod_used", format!("{used} / {listed}"))
            .hint(Some(text("cns_an_mod_used_hint"))),
        StillFigure::of("cns_an_mod_uses", number(usage))
            .recent(&recent)
            .changed(moved(usage, before)),
        StillFigure::of("cns_an_mod_latency", ms(by_run(spent).round() as i64))
            .hint(Some(text("cns_an_mod_latency_hint"))),
        StillFigure::of("cns_an_mod_error_rate", percent(by_run(errors) * 100.0, 1)),
    ]
}

fn card(daily: &[Day], picked: &Picked) -> Card {
    let names: Vec<String> = daily.iter().map(|day| short_day(&day.date_key)).collect();
    let layers = || {
        vec![Layer {
            label: text("cns_an_mod_uses"),
            color: BLUE,
            values: daily.iter().map(|day| day.usage as f64).collect(),
        }]
    };
    Card {
        name: "usage",
        title: text("cns_an_mod_by_day"),
        is_shown: true,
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
            Drawn::each(&names, layers, &whole, picked.drawing)
        },
    }
}

impl Row {
    /// `views`: those of its pages in the dashboard, when one is counted.
    fn of(module: &Module, views: Option<i64>) -> Self {
        let states: Vec<&str> = [
            module.is_used().then_some("used"),
            module.is_idle().then_some("idle"),
            module.has_errors().then_some("errors"),
        ]
        .into_iter()
        .flatten()
        .collect();
        let has_run = module.executions > 0;
        let or_nothing = |is_known: bool, said: String| {
            if is_known { said } else { NOTHING.to_string() }
        };
        let calls = count_of(module.api_calls, "cns_an_calls");
        let on = format!(
            "{} · {}",
            number(module.enabled_guilds),
            percent(module.activation_rate, 1)
        );
        Self {
            key: module.module.clone(),
            name: module_name(&module.module),
            states: states.join(" "),
            usage: module.total_usage,
            on: module.enabled_guilds,
            used: module.used_guilds,
            users: module.user_days,
            latency: module.avg_execution_ms,
            errors: module.error_rate,
            views: views.unwrap_or(0),
            said: Said {
                usage: number(module.total_usage),
                usage_about: format!("{} · {calls}", module.said_usage()),
                on: or_nothing(!module.is_general(), on),
                used: number(module.used_guilds),
                users: number(module.user_days),
                latency: or_nothing(has_run, ms(module.avg_execution_ms)),
                worst: if module.max_execution_ms > 0 {
                    let worst = ms(module.max_execution_ms);
                    text_with("cns_an_mod_worst", &[("time", &worst)])
                } else {
                    String::new()
                },
                errors: or_nothing(has_run, percent(module.error_rate, 1)),
                views: views.map_or_else(|| NOTHING.to_string(), number),
            },
            has_too_many_errors: has_run && module.error_rate > TOO_MANY_ERRORS,
            trend: module.badge(),
        }
    }
}
