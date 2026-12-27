//! `GET /api/admin/analytics/dashboard-usage`: what is read and done on the
//! dashboard. Visitors are counted once a day, nobody being followed from one
//! day to the next.
mod counted_reads;
mod counters;

use runique::prelude::Serialize;
use std::collections::BTreeMap;

use runique::{prelude::*, utils::aliases::ADb};

use super::{Admin, Asked, UtcDays, compares, kept_or_read, percent, text_asked};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use counted_reads::{
    Counted, EVERYWHERE, by_day, counted, servers, servers_by, tabs, totals, visitors,
};
use counters::{Day, Feature, Health, Page, Scope, Totals, Usage};
use entities_settings::dashboard_telemetry_daily_stat as stat;

const MOST_TABS: u64 = 200;

const MOST_HEALTH_ROWS: usize = 50;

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
struct Report<'a> {
    totals: Totals,
    pages: BTreeMap<&'a str, Page>,
    features: BTreeMap<&'a str, Feature>,
    dimensions: BTreeMap<(&'a str, &'a str), (i64, i64)>,
    health: BTreeMap<&'a str, Health>,
}

impl<'a> Report<'a> {
    fn of(rows: &'a [Counted]) -> Self {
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
                let key = (row.event.as_str(), row.dimension.as_str());
                let detail = report.dimensions.entry(key).or_default();
                detail.0 += row.count;
                detail.1 += row.value;
            }
            if matches!(
                row.event.as_str(),
                "api_latency" | "api_error" | "js_error" | "route_load"
            ) {
                let health = report.health.entry(&row.page);
                health.or_default().add(row);
            }
        }
        for (name, feature) in &mut report.features {
            feature.pages = opened.get(name).map_or(0, HashSet::len);
        }
        report
    }

    fn add_to_page(&mut self, row: &'a Counted) {
        let page = self.pages.entry(&row.page).or_insert_with(|| Page {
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
        let feature = self.features.entry(&row.feature);
        let feature = feature.or_insert_with(|| Feature {
            usage: Usage::default(),
            feature: row.feature.clone(),
            pages: 0,
        });
        feature.usage.add(&row.event, row.count, row.value);
    }
}

/// The pages with their errors and times, the most in trouble first.
fn worst_first(health: BTreeMap<&str, Health>) -> Vec<Health> {
    let mut health: Vec<Health> = health
        .into_iter()
        .map(|(page, health)| Health {
            page: page.to_string(),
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

#[derive(Serialize)]
pub struct ListedTab {
    pub page: String,
    pub tab: String,
    pub views: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedEventDetail {
    pub event: String,
    pub dimension: String,
    pub count: i64,
    pub value_sum: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UsageAnswer {
    from: String,
    to: String,
    totals: Totals,
    previous_totals: Option<Totals>,
    daily: Vec<Day>,
    pages: Vec<Page>,
    features: Vec<Feature>,
    tabs: Vec<ListedTab>,
    dimensions: Vec<ListedEventDetail>,
    health: Vec<Health>,
}

async fn usage(db: &ADb, scope: Scope<'_>, is_compared: bool) -> Result<UsageAnswer, DbErr> {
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

    let mut pages: Vec<Page> = report
        .pages
        .into_values()
        .filter(|Page { usage, .. }| usage.views > 0 || usage.saves > 0 || usage.api_errors > 0)
        .collect();
    pages.sort_by_key(|page| std::cmp::Reverse(page.usage.views));
    let mut features: Vec<Feature> = report.features.into_values().collect();
    features.sort_by_key(|feature| std::cmp::Reverse(feature.usage.views));
    let mut details: Vec<_> = report.dimensions.into_iter().collect();
    details.sort_by_key(|(_, (count, _))| std::cmp::Reverse(*count));
    let details = details
        .into_iter()
        .map(|((event, dimension), (count, value))| ListedEventDetail {
            event: event.to_string(),
            dimension: dimension.to_string(),
            count,
            value_sum: value,
        });
    let tabs = tabs
        .into_iter()
        .map(|(page, tab, views)| ListedTab { page, tab, views });
    let (first, last) = scope.days.keys();
    Ok(UsageAnswer {
        from: first,
        to: last,
        totals: report.totals,
        previous_totals: previous,
        daily: days.into_values().collect(),
        pages,
        features,
        tabs: tabs.collect(),
        dimensions: details.collect(),
        health: worst_first(report.health),
    })
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let scope = Scope {
        days: UtcDays::asked(&asked),
        guild_id: text_asked(&asked, "guildId").filter(|id| is_discord_id(id)),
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
