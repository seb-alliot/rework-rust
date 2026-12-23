//! `GET /api/admin/analytics/dashboard-usage`: what is read and done on the
//! dashboard. Visitors are counted once a day, nobody being followed from one
//! day to the next.
use std::collections::BTreeMap;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::FromQueryResult;
use sea_query::{Expr, Func, Order};

use super::{Admin, Asked, UtcDays, compares, kept_or_read, percent, sent};
use crate::{
    common::{format::is_discord_id, response::Failure},
    entities::{dashboard_telemetry_daily_stat as stat, dashboard_telemetry_visitor as visitor},
};

const MOST_TABS: u64 = 200;
const MOST_HEALTH_ROWS: usize = 50;
/// The visitors of the whole dashboard, whatever the page.
const EVERYWHERE: &str = "all";

/// The days read, on one server or on all.
#[derive(Clone, Copy)]
struct Scope<'a> {
    days: UtcDays,
    guild_id: Option<&'a str>,
}

impl Scope<'_> {
    fn stats(&self) -> Select<stat::Entity> {
        let (first, last) = self.days.keys();
        let rows = stat::Entity::find().filter(stat::Column::DateKey.between(first, last));
        match self.guild_id {
            Some(guild_id) => rows.filter(stat::Column::GuildId.eq(guild_id)),
            None => rows,
        }
    }

    fn visitors(&self) -> Select<visitor::Entity> {
        let (first, last) = self.days.keys();
        let rows = visitor::Entity::find().filter(visitor::Column::DateKey.between(first, last));
        match self.guild_id {
            Some(guild_id) => rows.filter(visitor::Column::GuildId.eq(guild_id)),
            None => rows,
        }
    }
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Usage {
    views: i64,
    visitor_days: i64,
    guilds: i64,
    active_ms: i64,
    time_samples: i64,
    saves: i64,
    save_errors: i64,
    api_errors: i64,
    blocked: i64,
    exits: i64,
}

impl Usage {
    fn add(&mut self, event: &str, count: i64, value: i64) {
        match event {
            "page_view" => self.views += count,
            "page_time" => {
                self.active_ms += value;
                self.time_samples += count;
            }
            "save" => self.saves += count,
            "save_error" => self.save_errors += count,
            "api_error" => self.api_errors += count,
            "blocked" => self.blocked += count,
            "page_exit" => self.exits += count,
            _ => {}
        }
    }
}

#[derive(Default, Serialize)]
struct Totals {
    #[serde(flatten)]
    usage: Usage,
    sessions: i64,
}

impl Totals {
    fn add(&mut self, event: &str, count: i64, value: i64) {
        self.usage.add(event, count, value);
        if event == "session_start" {
            self.sessions += count;
        }
    }
}

#[derive(Serialize)]
struct Page {
    #[serde(flatten)]
    usage: Usage,
    page: String,
    feature: String,
}

#[derive(Serialize)]
struct Feature {
    #[serde(flatten)]
    usage: Usage,
    feature: String,
    /// How many of its pages were opened.
    pages: usize,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    date_key: String,
    views: i64,
    visitor_days: i64,
    sessions: i64,
    saves: i64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Health {
    page: String,
    latency_samples: i64,
    latency_ms: i64,
    #[serde(skip)]
    slow: i64,
    slow_share: f64,
    api_errors: i64,
    js_errors: i64,
    route_load_ms: i64,
    route_loads: i64,
}

impl Health {
    fn add(&mut self, row: &Counted) {
        match row.event.as_str() {
            "api_latency" => {
                self.latency_samples += row.count;
                self.latency_ms += row.value;
                if row.dimension == "gt3000" {
                    self.slow += row.count;
                }
            }
            "api_error" => self.api_errors += row.count,
            "js_error" => self.js_errors += row.count,
            "route_load" => {
                self.route_loads += row.count;
                self.route_load_ms += row.value;
            }
            _ => {}
        }
    }

    fn errors(&self) -> i64 {
        self.api_errors + self.js_errors
    }

    fn mean_latency(&self) -> f64 {
        self.latency_ms as f64 / self.latency_samples.max(1) as f64
    }
}

/// What an event of a page adds up to over the period.
#[derive(FromQueryResult)]
struct Counted {
    page: String,
    feature: String,
    event: String,
    dimension: String,
    count: i64,
    value: i64,
}

async fn counted(db: &ADb, scope: Scope<'_>) -> Result<Vec<Counted>, DbErr> {
    let by = [
        stat::Column::Page,
        stat::Column::Feature,
        stat::Column::Event,
        stat::Column::Dimension,
    ];
    let mut rows = scope
        .stats()
        .select_only()
        .columns(by)
        .column_as(stat::Column::Count.sum(), "count")
        .column_as(stat::Column::ValueSum.sum(), "value");
    for column in by {
        rows = rows.group_by(column);
    }
    rows.into_model().all(db).await
}

/// The counts of each day, by event.
async fn by_day(db: &ADb, scope: Scope<'_>) -> Result<Vec<(String, String, i64)>, DbErr> {
    scope
        .stats()
        .select_only()
        .columns([stat::Column::DateKey, stat::Column::Event])
        .column_as(stat::Column::Count.sum(), "count")
        .filter(stat::Column::Event.is_in(["page_view", "session_start", "save"]))
        .group_by(stat::Column::DateKey)
        .group_by(stat::Column::Event)
        .into_tuple()
        .all(db)
        .await
}

async fn tabs(db: &ADb, scope: Scope<'_>) -> Result<Vec<(String, String, i64)>, DbErr> {
    scope
        .stats()
        .select_only()
        .columns([stat::Column::Page, stat::Column::Tab])
        .column_as(stat::Column::Count.sum(), "views")
        .filter(stat::Column::Event.eq("tab_view"))
        .filter(stat::Column::Tab.ne(""))
        .group_by(stat::Column::Page)
        .group_by(stat::Column::Tab)
        .order_by(stat::Column::Count.sum(), Order::Desc)
        .limit(MOST_TABS)
        .into_tuple()
        .all(db)
        .await
}

fn opened(scope: Scope<'_>) -> Select<stat::Entity> {
    scope
        .stats()
        .select_only()
        .filter(stat::Column::Event.eq("page_view"))
        .filter(stat::Column::GuildId.ne(""))
}

/// The servers whose dashboard was opened, by page or by feature.
async fn servers_by(
    db: &ADb,
    scope: Scope<'_>,
    column: stat::Column,
) -> Result<HashMap<String, i64>, DbErr> {
    let servers = Func::count_distinct(Expr::col(stat::Column::GuildId));
    let counts: Vec<(String, i64)> = opened(scope)
        .column(column)
        .expr_as(servers, "servers")
        .group_by(column)
        .into_tuple()
        .all(db)
        .await?;
    Ok(counts.into_iter().collect())
}

async fn servers(db: &ADb, scope: Scope<'_>) -> Result<i64, DbErr> {
    let servers = Func::count_distinct(Expr::col(stat::Column::GuildId));
    let count: Option<i64> = opened(scope)
        .expr_as(servers, "servers")
        .into_tuple()
        .one(db)
        .await?;
    Ok(count.unwrap_or(0))
}

/// The visitors of each day among those `rows` picks, by what they visited.
async fn visitors(
    db: &ADb,
    rows: Select<visitor::Entity>,
) -> Result<Vec<(String, String, i64)>, DbErr> {
    let people = Func::count_distinct(Expr::col(visitor::Column::VisitorHash));
    rows.select_only()
        .columns([visitor::Column::Scope, visitor::Column::DateKey])
        .expr_as(people, "visitors")
        .group_by(visitor::Column::Scope)
        .group_by(visitor::Column::DateKey)
        .into_tuple()
        .all(db)
        .await
}

/// The totals alone, for the period to compare with.
async fn totals(db: &ADb, scope: Scope<'_>) -> Result<Totals, DbErr> {
    let events = scope
        .stats()
        .select_only()
        .column(stat::Column::Event)
        .column_as(stat::Column::Count.sum(), "count")
        .column_as(stat::Column::ValueSum.sum(), "value")
        .group_by(stat::Column::Event)
        .into_tuple::<(String, i64, i64)>()
        .all(db);
    let everyone = scope
        .visitors()
        .filter(visitor::Column::Scope.eq(EVERYWHERE));
    let (events, visitors, servers) =
        tokio::try_join!(events, visitors(db, everyone), servers(db, scope))?;
    let mut totals = Totals::default();
    for (event, count, value) in &events {
        totals.add(event, *count, *value);
    }
    totals.usage.visitor_days = visitors.iter().map(|(.., count)| count).sum();
    totals.usage.guilds = servers;
    Ok(totals)
}

async fn previous(db: &ADb, scope: Scope<'_>, is_asked: bool) -> Result<Option<Totals>, DbErr> {
    if !is_asked {
        return Ok(None);
    }
    let days = scope.days.before();
    totals(db, Scope { days, ..scope }).await.map(Some)
}

/// Events of a visit rather than of a page.
fn is_of_visit(event: &str) -> bool {
    matches!(
        event,
        "session_start" | "session_env" | "palette" | "web_vital"
    )
}

/// The pages, their features, and what the events of the period detail.
#[derive(Default)]
struct Report {
    totals: Totals,
    pages: BTreeMap<String, Page>,
    features: BTreeMap<String, Feature>,
    dimensions: BTreeMap<(String, String), (i64, i64)>,
    health: BTreeMap<String, Health>,
}

impl Report {
    fn of(rows: &[Counted]) -> Self {
        let mut report = Self::default();
        let mut opened: HashMap<&str, HashSet<&str>> = HashMap::new();
        for row in rows {
            report.totals.add(&row.event, row.count, row.value);
            if !is_of_visit(&row.event) {
                report.add_to_page(row);
                if row.event == "page_view" {
                    opened.entry(&row.feature).or_default().insert(&row.page);
                }
            }
            if !row.dimension.is_empty() {
                let key = (row.event.clone(), row.dimension.clone());
                let detail = report.dimensions.entry(key).or_default();
                detail.0 += row.count;
                detail.1 += row.value;
            }
            if matches!(
                row.event.as_str(),
                "api_latency" | "api_error" | "js_error" | "route_load"
            ) {
                let health = report.health.entry(row.page.clone());
                health.or_default().add(row);
            }
        }
        for (name, feature) in &mut report.features {
            feature.pages = opened.get(name.as_str()).map_or(0, HashSet::len);
        }
        report
    }

    fn add_to_page(&mut self, row: &Counted) {
        let page = self.pages.entry(row.page.clone()).or_insert_with(|| Page {
            usage: Usage::default(),
            page: row.page.clone(),
            feature: String::new(),
        });
        if page.feature.is_empty() {
            page.feature.clone_from(&row.feature);
        }
        page.usage.add(&row.event, row.count, row.value);
        if row.feature.is_empty() {
            return;
        }
        let feature = self.features.entry(row.feature.clone());
        let feature = feature.or_insert_with(|| Feature {
            usage: Usage::default(),
            feature: row.feature.clone(),
            pages: 0,
        });
        feature.usage.add(&row.event, row.count, row.value);
    }

    fn health(self) -> Vec<Health> {
        let mut health: Vec<Health> = self
            .health
            .into_iter()
            .map(|(page, health)| Health {
                page,
                slow_share: percent(health.slow, health.latency_samples),
                ..health
            })
            .collect();
        health.sort_by(|a, b| {
            let by_errors = b.errors().cmp(&a.errors());
            by_errors.then_with(|| b.mean_latency().total_cmp(&a.mean_latency()))
        });
        health.truncate(MOST_HEALTH_ROWS);
        health
    }
}

async fn usage(db: &ADb, scope: Scope<'_>, is_compared: bool) -> Result<Value, DbErr> {
    let (rows, daily, tabs, by_page, by_feature, servers, visitors, previous) = tokio::try_join!(
        counted(db, scope),
        by_day(db, scope),
        tabs(db, scope),
        servers_by(db, scope, stat::Column::Page),
        servers_by(db, scope, stat::Column::Feature),
        servers(db, scope),
        visitors(db, scope.visitors()),
        previous(db, scope, is_compared),
    )?;

    let mut days: BTreeMap<String, Day> = scope
        .days
        .each()
        .map(|date_key| {
            let day = Day {
                date_key: date_key.clone(),
                ..Day::default()
            };
            (date_key, day)
        })
        .collect();
    for (date_key, event, count) in &daily {
        let Some(day) = days.get_mut(date_key) else {
            continue;
        };
        match event.as_str() {
            "page_view" => day.views += count,
            "session_start" => day.sessions += count,
            _ => day.saves += count,
        }
    }
    let mut visitor_days: HashMap<&str, i64> = HashMap::new();
    for (visited, date_key, count) in &visitors {
        *visitor_days.entry(visited).or_default() += count;
        if visited == EVERYWHERE
            && let Some(day) = days.get_mut(date_key)
        {
            day.visitor_days = *count;
        }
    }
    let visitors_of = |visited: &str| visitor_days.get(visited).copied().unwrap_or(0);

    let mut report = Report::of(&rows);
    report.totals.usage.visitor_days = visitors_of(EVERYWHERE);
    report.totals.usage.guilds = servers;
    for page in report.pages.values_mut() {
        page.usage.visitor_days = visitors_of(&format!("page:{}", page.page));
        page.usage.guilds = by_page.get(&page.page).copied().unwrap_or(0);
    }
    for feature in report.features.values_mut() {
        feature.usage.visitor_days = visitors_of(&format!("feature:{}", feature.feature));
        feature.usage.guilds = by_feature.get(&feature.feature).copied().unwrap_or(0);
    }

    let mut pages: Vec<&Page> = report
        .pages
        .values()
        .filter(|Page { usage, .. }| usage.views > 0 || usage.saves > 0 || usage.api_errors > 0)
        .collect();
    pages.sort_by_key(|page| std::cmp::Reverse(page.usage.views));
    let mut features: Vec<&Feature> = report.features.values().collect();
    features.sort_by_key(|feature| std::cmp::Reverse(feature.usage.views));
    let mut details: Vec<_> = report.dimensions.iter().collect();
    details.sort_by_key(|(_, (count, _))| std::cmp::Reverse(*count));
    let details: Vec<Value> = details
        .into_iter()
        .map(|((event, dimension), (count, value))| {
            json!({ "event": event, "dimension": dimension, "count": count, "valueSum": value })
        })
        .collect();
    let tabs: Vec<Value> = tabs
        .into_iter()
        .map(|(page, tab, views)| json!({ "page": page, "tab": tab, "views": views }))
        .collect();
    let daily: Vec<&Day> = days.values().collect();
    let (first, last) = scope.days.keys();
    let mut answer = json!({
        "from": first,
        "to": last,
        "totals": report.totals,
        "previousTotals": previous,
        "daily": daily,
        "pages": pages,
        "features": features,
        "tabs": tabs,
        "dimensions": details,
    });
    answer["health"] = json!(report.health());
    Ok(answer)
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let scope = Scope {
        days: UtcDays::asked(&asked),
        guild_id: sent(&asked, "guildId").filter(|id| is_discord_id(id)),
    };
    let is_compared = compares(&asked);
    let (first, last) = scope.days.keys();
    let key = format!(
        "admin:dashboard-usage:{first}:{last}:{}:{}",
        scope.guild_id.unwrap_or(EVERYWHERE),
        u8::from(is_compared)
    );
    kept_or_read(&engine, &key, usage(&engine.db, scope, is_compared)).await
}
