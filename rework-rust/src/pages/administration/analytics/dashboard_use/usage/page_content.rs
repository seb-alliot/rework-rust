//! What the page shows of what is asked.
use runique::prelude::*;

use super::{
    FEWEST_FEATURES, MOST_FEATURES, MOST_PAGES, MOST_TABS, SLOW_SHARE,
    bot_answers::{Counts, Health, Opened, Usage},
    measures::{average, cards, metrics},
    share_of,
};
use crate::{
    analytics::{
        Asked, Picked,
        dashboard_use::usage_details::Details,
        names::{feature_name, page_name, tab_name},
        wording::{Line, count_of, drawn, time_spent},
    },
    layout::{figures::NOTHING, searched_list::ListTools},
    servers::server_sheet::overview::Card,
};
use pages_core::dashboard::shared::{
    figures::measures::MetricTab,
    writing::translated_texts::{number, percent, text_with},
};

/// What `pages/administration/analytics/usage.html` shows.
#[derive(Serialize)]
pub(super) struct UsageShown {
    pub(super) server: ServerFilter,
    /// `None` when it couldn't be read.
    pub(super) read: Option<Read>,
    pub(super) tools: ListTools,
    pub(super) pages: Vec<PageRow>,
    pub(super) first_pages: usize,
}

/// The only server read, among them all.
#[derive(Serialize)]
pub(super) struct ServerFilter {
    /// What was written, wrong or not.
    written: String,
    is_wrong: bool,
    /// What the form sends along with it.
    kept: Vec<(&'static str, &'static str)>,
    remove: Option<Remove>,
}

#[derive(Serialize)]
struct Remove {
    label: String,
    href: String,
}

#[derive(Serialize)]
pub(super) struct Read {
    metrics: Vec<MetricTab>,
    cards: Vec<Card>,
    /// Said under the title of the curves.
    about: String,
    features: Vec<Line>,
    least: Vec<Line>,
    tabs: Vec<Line>,
    exits: Vec<Line>,
    blocked: Vec<Line>,
    details: Details,
    health: Vec<HealthRow>,
}

/// A page, with what the script sorts it by.
#[derive(Serialize)]
pub(super) struct PageRow {
    name: String,
    about: String,
    pub(super) views: i64,
    visitors: i64,
    servers: i64,
    time: f64,
    pub(super) saves: i64,
    save_rate: f64,
    errors: i64,
    exits: i64,
    said: PageSaid,
}

#[derive(Serialize)]
struct PageSaid {
    views: String,
    visitors: String,
    servers: String,
    time: String,
    saves: String,
    save_rate: String,
    errors: String,
    exits: String,
}

#[derive(Serialize)]
struct HealthRow {
    name: String,
    reads: String,
    latency: String,
    slow: String,
    is_slow: bool,
    /// Empty without any.
    api_errors: String,
    js_errors: String,
    load: String,
}

impl ServerFilter {
    pub(super) fn of(picked: &Picked, asked: &Asked) -> Self {
        let written = asked.guild.as_deref().unwrap_or_default().trim();
        let compare = if picked.is_compared {
            crate::analytics::ON
        } else {
            ""
        };
        let kept = [
            ("period", picked.period),
            ("compare", compare),
            ("curve", picked.curve),
            ("drawing", picked.drawing),
        ];
        Self {
            is_wrong: !written.is_empty() && picked.guild.is_empty(),
            written: written.to_string(),
            kept: kept
                .into_iter()
                .filter(|(_, kept)| !kept.is_empty())
                .collect(),
            remove: (!picked.guild.is_empty()).then(|| Remove {
                label: text_with("cns_an_use_unfilter", &[("id", &picked.guild)]),
                href: Picked {
                    guild: String::new(),
                    ..picked.clone()
                }
                .link(),
            }),
        }
    }
}

impl Read {
    pub(super) fn of(usage: Usage, picked: &Picked) -> Self {
        let totals = &usage.totals.counts;
        let servers = count_of(totals.guilds, "cns_an_servers_active");
        let features = usage.features.iter().take(MOST_FEATURES);
        let least = usage.features.iter().rev().take(FEWEST_FEATURES);
        let tabs = usage.tabs.iter().take(MOST_TABS).map(|tab| {
            let name = tab_name(&tab.page, &tab.tab);
            Line::count(format!("{} › {name}", page_name(&tab.page)), tab.views)
        });
        let most = |of: fn(&Counts) -> i64| {
            let mut pages: Vec<&Opened> = usage
                .pages
                .iter()
                .filter(|page| of(&page.counts) > 0)
                .collect();
            pages.sort_by_key(|page| std::cmp::Reverse(of(&page.counts)));
            pages.truncate(MOST_PAGES);
            pages
        };
        let blocked = most(|counts| counts.blocked).into_iter().map(|page| {
            Line::count(page_name(&page.page), page.counts.blocked).sub(feature_name(&page.feature))
        });
        let exits = most(|counts| counts.exits)
            .into_iter()
            .map(|page| page.exits());
        Self {
            metrics: metrics(&usage, picked),
            cards: cards(&usage.daily, picked),
            about: text_with(
                "cns_an_use_curve_about",
                &[
                    ("servers", &servers),
                    ("time", &time_spent(totals.time_by_view())),
                    ("total", &time_spent(totals.active_ms as f64)),
                ],
            ),
            features: drawn(features.map(Opened::feature_line).collect()),
            least: drawn(
                least
                    .map(|feature| {
                        Line::count(feature_name(&feature.feature), feature.counts.views)
                            .sub(count_of(feature.counts.guilds, "cns_result"))
                    })
                    .collect(),
            ),
            tabs: drawn(tabs.collect()),
            exits: drawn(exits.collect()),
            blocked: drawn(blocked.collect()),
            details: Details::of(&usage.dimensions),
            health: usage.health.iter().map(HealthRow::of).collect(),
        }
    }
}

impl PageRow {
    pub(super) fn of(page: &Opened) -> Self {
        let counts = &page.counts;
        let time = counts.time_by_view();
        let save_rate = share_of(counts.saves, counts.views);
        let errors = counts.api_errors + counts.save_errors;
        Self {
            name: page_name(&page.page),
            about: format!("{} · {}", page.page, feature_name(&page.feature)),
            views: counts.views,
            visitors: counts.visitor_days,
            servers: counts.guilds,
            time,
            saves: counts.saves,
            save_rate,
            errors,
            exits: counts.exits,
            said: PageSaid {
                views: number(counts.views),
                visitors: number(counts.visitor_days),
                servers: number(counts.guilds),
                time: time_spent(time),
                saves: number(counts.saves),
                save_rate: if counts.views > 0 {
                    percent(save_rate, 1)
                } else {
                    NOTHING.to_string()
                },
                errors: number(errors),
                exits: number(counts.exits),
            },
        }
    }
}

impl HealthRow {
    pub(super) fn of(health: &Health) -> Self {
        let errors = |count: i64| {
            if count > 0 {
                number(count)
            } else {
                String::new()
            }
        };
        Self {
            name: page_name(&health.page),
            reads: number(health.latency_samples),
            latency: average(health.latency_ms, health.latency_samples),
            slow: percent(health.slow_share, 1),
            is_slow: health.slow_share >= SLOW_SHARE,
            api_errors: errors(health.api_errors),
            js_errors: errors(health.js_errors),
            load: average(health.route_load_ms, health.route_loads),
        }
    }
}
