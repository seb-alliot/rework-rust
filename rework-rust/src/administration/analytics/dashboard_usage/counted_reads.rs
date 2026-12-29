//! The counters read in the database.
use runique::sea_orm::FromQueryResult;
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    MOST_TABS,
    counters::{Scope, Totals},
};
use entities_settings::{
    dashboard_telemetry_daily_stat as stat, dashboard_telemetry_visitor as visitor,
};
use sea_query::{Expr, Func, Order};

/// The visitors of the whole dashboard, whatever the page.
pub(super) const EVERYWHERE: &str = "all";

/// What an event of a page adds up to over the period.
#[derive(FromQueryResult)]
pub(super) struct Counted {
    pub(super) page: String,
    pub(super) feature: String,
    pub(super) event: String,
    pub(super) dimension: String,
    pub(super) count: i64,
    pub(super) value: i64,
}

pub(super) async fn counted(db: &ADb, scope: Scope<'_>) -> Result<Vec<Counted>, DbErr> {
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
pub(super) async fn by_day(
    db: &ADb,
    scope: Scope<'_>,
) -> Result<Vec<(String, String, i64)>, DbErr> {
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

pub(super) async fn tabs(db: &ADb, scope: Scope<'_>) -> Result<Vec<(String, String, i64)>, DbErr> {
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

fn dashboard_openings(scope: Scope<'_>) -> Select<stat::Entity> {
    scope
        .stats()
        .select_only()
        .filter(stat::Column::Event.eq("page_view"))
        .filter(stat::Column::GuildId.ne(""))
}

/// The servers whose dashboard was opened, by page or by feature.
pub(super) async fn servers_by(
    db: &ADb,
    scope: Scope<'_>,
    column: stat::Column,
) -> Result<HashMap<String, i64>, DbErr> {
    let servers = Func::count_distinct(Expr::col(stat::Column::GuildId));
    let counts: Vec<(String, i64)> = dashboard_openings(scope)
        .column(column)
        .expr_as(servers, "servers")
        .group_by(column)
        .into_tuple()
        .all(db)
        .await?;
    Ok(counts.into_iter().collect())
}

pub(super) async fn servers(db: &ADb, scope: Scope<'_>) -> Result<i64, DbErr> {
    let servers = Func::count_distinct(Expr::col(stat::Column::GuildId));
    let count: Option<i64> = dashboard_openings(scope)
        .expr_as(servers, "servers")
        .into_tuple()
        .one(db)
        .await?;
    Ok(count.unwrap_or(0))
}

/// The visitors of each day among those `rows` picks, by what they visited.
pub(super) async fn visitors(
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
pub(super) async fn totals(db: &ADb, scope: Scope<'_>) -> Result<Totals, DbErr> {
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
