//! What the page shows of what is asked.
use runique::prelude::*;

use super::{
    MOST_IDLE, MOST_USED, TOO_MANY_ERRORS,
    bot_answers::{Day, Fleet, Module},
    milliseconds_text,
};
use crate::{
    analytics::{
        Picked,
        names::module_name,
        wording::{Line, count_of, drawn, drawn_against, moved},
    },
    layout::{
        figures::{NOTHING, StillFigure},
        searched_list::ListTools,
    },
    servers::server_sheet::overview::{BLUE, Card, Drawn, drawings, whole_number_text},
};
use pages_core::dashboard::shared::{
    figures::charts::Layer,
    writing::translated_texts::{number, percent, short_day, text, text_with},
};

/// What `pages/administration/analytics/modules.html` shows.
#[derive(Serialize)]
pub(super) struct ModulesShown {
    /// `None` when it couldn't be read.
    pub(super) read: Option<Read>,
    pub(super) tools: ListTools,
    pub(super) rows: Vec<Row>,
}

#[derive(Serialize)]
pub(super) struct Read {
    figures: Vec<StillFigure>,
    cards: Vec<Card>,
    most: Vec<Line>,
    on: Vec<Line>,
    idle: Vec<Line>,
}

/// A module, with what the script sorts it by.
#[derive(Serialize)]
pub(super) struct Row {
    key: String,
    name: String,
    /// `used`, `idle` and `errors`.
    states: String,
    usage: i64,
    on: i64,
    used: i64,
    users: i64,
    latency: i64,
    pub(super) errors: f64,
    pub(super) views: i64,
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
pub(super) struct Badge {
    pub(super) label: String,
    /// Empty for a mere text.
    pub(super) tone: &'static str,
}

impl Read {
    pub(super) fn of(fleet: &Fleet, picked: &Picked) -> Self {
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
        StillFigure::of(
            "cns_an_mod_latency",
            milliseconds_text(by_run(spent).round() as i64),
        )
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
            Drawn::each(&names, layers, &whole_number_text, picked.drawing)
        },
    }
}

impl Row {
    /// `views`: those of its pages in the dashboard, when one is counted.
    pub(super) fn of(module: &Module, views: Option<i64>) -> Self {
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
                latency: or_nothing(has_run, milliseconds_text(module.avg_execution_ms)),
                worst: if module.max_execution_ms > 0 {
                    let worst = milliseconds_text(module.max_execution_ms);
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
