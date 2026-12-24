//! `/admin/performance`: the queries that weigh the most on the database since
//! the bot started, as `admin/Performance.svelte`. The total time comes first: a
//! quick query asked a hundred thousand times costs more than a slow report.
use runique::prelude::*;

use crate::{
    layout::{
        console::Console,
        figures::{NOTHING, Tile, compact, share},
        searched_list::ListTools,
        visit::Visit,
    },
    overview::uptime,
};
use pages_core::dashboard::shared::writing::translated_texts::{
    Texts, decimal, number, text, text_with, texts,
};

const TEMPLATE: &str = "pages/administration/performance.html";
const PATH: &str = "/admin/performance";
const API: &str = "/api/admin/query-stats?limit=200";
const MS_PER_SECOND: f64 = 1000.0;
const MS_PER_MINUTE: f64 = 60_000.0;
/// Under which a decimal says something.
const FEW_MS: f64 = 10.0;
/// The narrowest gauge still seen, in percents.
const NARROWEST: f64 = 2.0;

const TEXTS: &[&str] = &[
    "cns_prf_col_average",
    "cns_prf_col_calls",
    "cns_prf_col_query",
    "cns_prf_col_total",
    "cns_prf_col_worst",
    "cns_prf_errors",
    "cns_prf_no_replica",
    "cns_prf_none",
    "cns_prf_none_about",
    "cns_prf_none_found",
    "cns_prf_none_found_about",
    "cns_prf_pick_slow",
    "cns_prf_replica",
    "cns_refresh",
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    uptime_seconds: i64,
    read_replica_configured: bool,
    entries: Vec<Query>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Query {
    key: String,
    count: i64,
    total_ms: f64,
    max_ms: f64,
    avg_ms: f64,
    slow_count: i64,
    error_count: i64,
}

/// What `pages/administration/performance.html` shows.
#[derive(Serialize)]
struct PerformancePage {
    /// Why there is no profile.
    failure: Option<String>,
    has_replica: bool,
    tiles: Vec<Tile>,
    tools: ListTools,
    rows: Vec<Row>,
    text: Texts,
}

/// A query, with what the script sorts it by.
#[derive(Serialize)]
struct Row {
    key: String,
    /// `slow` and `failed`, when it was.
    states: String,
    /// Of the time of them all, in percents.
    width: f64,
    total_ms: f64,
    count: i64,
    average_ms: f64,
    worst_ms: f64,
    slow: i64,
    failed: i64,
    said: Said,
}

#[derive(Serialize)]
struct Said {
    total: String,
    count: String,
    average: String,
    worst: String,
    slow: String,
    failed: String,
}

pub async fn performance(visit: Visit) -> Response {
    let (profile, failure) = match visit.ask_bot_or_say::<Profile>(API).await {
        Ok(profile) => (Some(profile), None),
        Err(why) => (None, Some(why)),
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_prf_desc"));
    let tiles = tiles(profile.as_ref());
    let has_replica = profile
        .as_ref()
        .is_some_and(|profile| profile.read_replica_configured);
    let queries = profile.map(|profile| profile.entries).unwrap_or_default();
    let having = |of: fn(&Query) -> i64| queries.iter().filter(|query| of(query) > 0).count();
    let tools = ListTools::of(
        "cns_prf_search",
        ("cns_prf_count_one", "cns_prf_count_many"),
        &[
            ("", "cns_prf_all", queries.len()),
            (
                "slow",
                "cns_prf_pick_slow",
                having(|query| query.slow_count),
            ),
            (
                "failed",
                "cns_prf_pick_failed",
                having(|query| query.error_count),
            ),
        ],
    );
    let whole: f64 = queries.iter().map(|query| query.total_ms).sum();
    let page = PerformancePage {
        failure,
        has_replica,
        tiles,
        tools,
        rows: queries
            .into_iter()
            .map(|query| Row::of(query, whole))
            .collect(),
        text: texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "performance", &page).await
}

/// `850 ms`, `1.2 s` or `3.4 min`.
fn time(ms: f64) -> String {
    let (name, value, digits) = if ms >= MS_PER_MINUTE {
        ("cns_minutes", ms / MS_PER_MINUTE, 1)
    } else if ms >= MS_PER_SECOND {
        ("cns_seconds", ms / MS_PER_SECOND, 1)
    } else {
        ("cns_ms", ms, usize::from(ms < FEW_MS))
    };
    text_with(name, &[("n", &decimal(value, digits))])
}

fn tiles(profile: Option<&Profile>) -> Vec<Tile> {
    let queries = profile.map_or(&[][..], |profile| &profile.entries);
    let count: i64 = queries.iter().map(|query| query.count).sum();
    let ms: f64 = queries.iter().map(|query| query.total_ms).sum();
    let slow: i64 = queries.iter().map(|query| query.slow_count).sum();
    let failed: i64 = queries.iter().map(|query| query.error_count).sum();
    let tile = |label: &str, value: String, hint: String, icon, tone| Tile {
        label: text(label),
        value: if profile.is_some() {
            value
        } else {
            NOTHING.to_string()
        },
        hint,
        icon,
        tone,
        spark: None,
        href: "",
    };
    let since = profile.map(|profile| uptime(profile.uptime_seconds));
    let since = since.map(|time| text_with("cns_prf_since", &[("time", &time)]));
    let average = (count > 0).then(|| time(ms / count as f64));
    let average = average.map(|time| text_with("cns_prf_average", &[("time", &time)]));
    let slow_share = profile.map(|_| share(slow as f64, count as f64, 2));
    vec![
        tile(
            "cns_prf_queries",
            compact(count as f64),
            since.unwrap_or_default(),
            "database",
            "primary",
        ),
        tile(
            "cns_prf_time",
            time(ms),
            average.unwrap_or_default(),
            "clock",
            "info",
        ),
        tile(
            "cns_prf_slow",
            number(slow),
            slow_share.unwrap_or_default(),
            "alert-triangle",
            if slow > 0 { "warning" } else { "success" },
        ),
        tile(
            "cns_prf_errors",
            number(failed),
            String::new(),
            "alert-octagon",
            if failed > 0 { "danger" } else { "success" },
        ),
    ]
}

impl Row {
    fn of(query: Query, whole: f64) -> Self {
        let states: Vec<&str> = [
            (query.slow_count > 0).then_some("slow"),
            (query.error_count > 0).then_some("failed"),
        ]
        .into_iter()
        .flatten()
        .collect();
        Self {
            states: states.join(" "),
            width: if whole > 0.0 {
                (query.total_ms / whole * 100.0).max(NARROWEST)
            } else {
                0.0
            },
            said: Said {
                total: time(query.total_ms),
                count: compact(query.count as f64),
                average: time(query.avg_ms),
                worst: time(query.max_ms),
                slow: number(query.slow_count),
                failed: number(query.error_count),
            },
            key: query.key,
            total_ms: query.total_ms,
            count: query.count,
            average_ms: query.avg_ms,
            worst_ms: query.max_ms,
            slow: query.slow_count,
            failed: query.error_count,
        }
    }
}
