//! `/admin/analytics/usage`: what those who run a server open in the dashboard,
//! for how long, what they save, and where it fails them, as
//! `admin/analytics/DashboardUsageTab.svelte`. A visitor is counted once a day:
//! nobody is followed from one day to the next.
use runique::prelude::*;

use super::{
    Asked, Picked,
    names::{feature_name, page_name, tab_name},
    or_note,
    usage_details::{Detail, Details},
    wording::{Line, count_of, drawn, moved, time_spent},
};
use crate::{
    administration::analytics::dashboard_usage,
    pages::{
        administration::{
            figures::NOTHING,
            searched_list::ListTools,
            server_sheet::overview::{BLUE, Card, Drawn, GREEN, ORANGE, YELLOW, drawings, whole},
            visit::Visit,
        },
        dashboard::shared::{
            charts::Layer,
            measures::MetricTab,
            route_answers::read_long_answer_or_say,
            translated_texts::{decimal, number, percent, short_day, text, text_with},
        },
    },
};

const TEMPLATE: &str = "pages/administration/analytics/usage.html";
/// The curves, by what they are of, and the title of each.
pub(super) const CURVES: [(&str, &str); 4] = [
    ("views", "cns_an_use_views"),
    ("visitorDays", "cns_an_use_visitors"),
    ("sessions", "cns_an_use_sessions"),
    ("saves", "cns_an_use_saves"),
];
const COLORS: [&str; 4] = [BLUE, ORANGE, GREEN, YELLOW];
const MOST_FEATURES: usize = 15;
const FEWEST_FEATURES: usize = 8;
const MOST_TABS: usize = 15;
const MOST_PAGES: usize = 10;
/// How many pages the table shows until all are asked for.
const FIRST_PAGES: usize = 15;
/// From there on, too many answers take over three seconds.
const SLOW_SHARE: f64 = 10.0;

const TEXTS: &[&str] = &[
    "anx_delta_vs_previous",
    "cns_act_too_short",
    "cns_an_use_api_errors",
    "cns_an_use_blocked",
    "cns_an_use_blocked_about",
    "cns_an_use_blocked_none",
    "cns_an_use_col_api_errors",
    "cns_an_use_col_errors",
    "cns_an_use_col_exits",
    "cns_an_use_col_js_errors",
    "cns_an_use_col_latency",
    "cns_an_use_col_load",
    "cns_an_use_col_page",
    "cns_an_use_col_reads",
    "cns_an_use_col_save_rate",
    "cns_an_use_col_saves",
    "cns_an_use_col_slow",
    "cns_an_use_col_time",
    "cns_an_use_col_views",
    "cns_an_use_col_visitors",
    "cns_an_use_devices",
    "cns_an_use_devices_about",
    "cns_an_use_display",
    "cns_an_use_display_about",
    "cns_an_use_entries",
    "cns_an_use_entries_about",
    "cns_an_use_exits",
    "cns_an_use_exits_about",
    "cns_an_use_features",
    "cns_an_use_features_about",
    "cns_an_use_figures",
    "cns_an_use_filter",
    "cns_an_use_guild",
    "cns_an_use_guild_ph",
    "cns_an_use_guild_wrong",
    "cns_an_use_health_none",
    "cns_an_use_health_none_about",
    "cns_an_use_js_errors",
    "cns_an_use_least",
    "cns_an_use_least_about",
    "cns_an_use_no_error",
    "cns_an_use_none",
    "cns_an_use_note",
    "cns_an_use_nothing",
    "cns_an_use_pages_all",
    "cns_an_use_pages_first",
    "cns_an_use_pages_none",
    "cns_an_use_pages_none_about",
    "cns_an_use_palette",
    "cns_an_use_palette_none",
    "cns_an_use_speed",
    "cns_an_use_speed_about",
    "cns_an_use_tabs",
    "cns_an_use_tabs_none",
    "cns_an_use_unsaved",
    "cns_an_use_unsaved_about",
    "cns_drawing_label",
    "cns_space_servers",
];

/// What `/api/admin/analytics/dashboard-usage` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Usage {
    totals: Totals,
    previous_totals: Option<Totals>,
    daily: Vec<Day>,
    pages: Vec<Opened>,
    features: Vec<Opened>,
    tabs: Vec<Tab>,
    dimensions: Vec<Detail>,
    health: Vec<Health>,
}

#[derive(Deserialize)]
struct Totals {
    #[serde(flatten)]
    counts: Counts,
    sessions: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Counts {
    views: i64,
    visitor_days: i64,
    guilds: i64,
    active_ms: i64,
    saves: i64,
    save_errors: i64,
    api_errors: i64,
    blocked: i64,
    exits: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    date_key: String,
    views: i64,
    visitor_days: i64,
    sessions: i64,
    saves: i64,
}

/// A page, or a module and all its pages.
#[derive(Deserialize)]
struct Opened {
    /// Empty for a module.
    #[serde(default)]
    page: String,
    feature: String,
    #[serde(flatten)]
    counts: Counts,
}

#[derive(Deserialize)]
struct Tab {
    page: String,
    tab: String,
    views: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Health {
    page: String,
    latency_samples: i64,
    latency_ms: i64,
    slow_share: f64,
    api_errors: i64,
    js_errors: i64,
    route_load_ms: i64,
    route_loads: i64,
}

/// What `pages/administration/analytics/usage.html` shows.
#[derive(Serialize)]
struct UsageShown {
    server: ServerFilter,
    /// `None` when it couldn't be read.
    read: Option<Read>,
    tools: ListTools,
    pages: Vec<PageRow>,
    first_pages: usize,
}

/// The only server read, among them all.
#[derive(Serialize)]
struct ServerFilter {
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
struct Read {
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
struct PageRow {
    name: String,
    about: String,
    views: i64,
    visitors: i64,
    servers: i64,
    time: f64,
    saves: i64,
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

pub(super) async fn show(visit: Visit, picked: &Picked, asked: &Asked) -> Response {
    let mut asks = picked.asks();
    if !picked.guild.is_empty() {
        asks.insert("guildId".to_string(), picked.guild.clone());
    }
    let answer = dashboard_usage::read(visit.engine(), visit.admin(), Query(asks));
    let mut failure = None;
    let usage = or_note(read_long_answer_or_say::<Usage>(answer).await, &mut failure);
    let pages: Vec<PageRow> = usage
        .as_ref()
        .map(|usage| usage.pages.iter().map(PageRow::of).collect())
        .unwrap_or_default();
    let shown = UsageShown {
        server: ServerFilter::of(picked, asked),
        read: usage.map(|usage| Read::of(usage, picked)),
        tools: ListTools::of(
            "cns_an_use_search",
            ("cns_ftp_count_one", "cns_ftp_count_many"),
            &[("", "cns_filter_all", pages.len())],
        ),
        pages,
        first_pages: FIRST_PAGES,
    };
    picked.send(visit, TEMPLATE, TEXTS, failure, shown).await
}

/// `part` in percents of `whole`, 0 of nothing.
fn share_of(part: i64, whole: i64) -> f64 {
    if whole > 0 {
        part as f64 / whole as f64 * 100.0
    } else {
        0.0
    }
}

/// `120 ms` on average, or a dash.
fn average(ms: i64, count: i64) -> String {
    if count <= 0 {
        return NOTHING.to_string();
    }
    let average = (ms as f64 / count as f64).round() as i64;
    text_with("cns_ms", &[("n", &number(average))])
}

impl ServerFilter {
    fn of(picked: &Picked, asked: &Asked) -> Self {
        let written = asked.guild.as_deref().unwrap_or_default().trim();
        let compare = if picked.is_compared { super::ON } else { "" };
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

impl Counts {
    /// The time a view was looked at, in milliseconds.
    fn time_by_view(&self) -> f64 {
        if self.views > 0 {
            self.active_ms as f64 / self.views as f64
        } else {
            0.0
        }
    }
}

impl Read {
    fn of(usage: Usage, picked: &Picked) -> Self {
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

impl Day {
    fn count_of(&self, curve: &str) -> f64 {
        let count = match curve {
            "visitorDays" => self.visitor_days,
            "sessions" => self.sessions,
            "saves" => self.saves,
            _ => self.views,
        };
        count as f64
    }
}

fn metrics(usage: &Usage, picked: &Picked) -> Vec<MetricTab> {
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

fn cards(daily: &[Day], picked: &Picked) -> Vec<Card> {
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
                    Drawn::each(&names, layers, &whole, picked.drawing)
                },
            }
        })
        .collect()
}

impl Opened {
    fn feature_line(&self) -> Line {
        let counts = &self.counts;
        let about = text_with(
            "cns_an_use_features_sub",
            &[
                (
                    "visitors",
                    &count_of(counts.visitor_days, "cns_an_visitors"),
                ),
                ("servers", &count_of(counts.guilds, "cns_result")),
                ("time", &time_spent(counts.time_by_view())),
                ("saves", &count_of(counts.saves, "cns_an_saves")),
            ],
        );
        Line::count(feature_name(&self.feature), counts.views).sub(about)
    }

    fn exits(&self) -> Line {
        let Counts { exits, views, .. } = self.counts;
        let share = percent(share_of(exits, views), 1);
        let share = text_with("cns_an_use_of_views", &[("share", &share)]);
        let said = format!("{} · {share}", number(exits));
        Line::new(page_name(&self.page), exits as f64, said)
    }
}

impl PageRow {
    fn of(page: &Opened) -> Self {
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
    fn of(health: &Health) -> Self {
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
