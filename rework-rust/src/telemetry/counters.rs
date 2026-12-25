//! The counters of the day, added up in memory and written every minute: each
//! open tab sends some twice as often.
use std::{
    mem,
    sync::{Mutex, MutexGuard, OnceLock, PoisonError},
};

use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{Alias, OnConflict};

use super::entry::{Entry, Key};
use base::common::database::db::now;
use entities_settings::{
    dashboard_telemetry_daily_stat as stat, dashboard_telemetry_daily_stat::Column,
    dashboard_telemetry_visitor as visitor,
};

const FLUSH_PERIOD: Duration = Duration::from_secs(60);
/// Past this many lines in memory, they are written without waiting.
const MAX_WAITING: usize = 50_000;
/// The most lines in one query.
const LINES: usize = 500;
/// The columns are 32 bits wide.
const MAX_SUM: i64 = 1_500_000_000;

#[derive(Default)]
struct Waiting {
    /// By day and key, how many times and the sum of the values.
    counters: HashMap<(String, Key), (i64, i64)>,
    visits: HashSet<Visit>,
}

/// Someone seen in a day on a page, a module, or anywhere (`all`).
#[derive(PartialEq, Eq, Hash)]
struct Visit {
    date: String,
    guild_id: String,
    scope: String,
    visitor: String,
}

static WAITING: LazyLock<Mutex<Waiting>> = LazyLock::new(Mutex::default);

/// Where to write, known from the first counters on.
static DB: OnceLock<ADb> = OnceLock::new();

fn waiting() -> MutexGuard<'static, Waiting> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn add(db: &ADb, date: &str, entries: Vec<Entry>, visitor: Option<&str>) {
    DB.get_or_init(|| {
        tokio::spawn(async {
            loop {
                tokio::time::sleep(FLUSH_PERIOD).await;
                flush().await;
            }
        });
        db.clone()
    });

    let mut waiting = waiting();
    for Entry {
        key,
        count,
        value_sum,
    } in entries
    {
        if let Some(visitor) = visitor {
            waiting
                .visits
                .extend(scopes(&key).into_iter().map(|scope| Visit {
                    date: date.to_string(),
                    guild_id: key.guild_id.clone(),
                    scope,
                    visitor: visitor.to_string(),
                }));
        }
        let (counted, sum) = waiting.counters.entry((date.to_string(), key)).or_default();
        *counted = (*counted + count).min(MAX_SUM);
        *sum = (*sum + value_sum).min(MAX_SUM);
    }
    if waiting.counters.len() + waiting.visits.len() >= MAX_WAITING {
        tokio::spawn(flush());
    }
}

/// Where the event counts its visitor: only arriving somewhere does.
fn scopes(key: &Key) -> Vec<String> {
    let mut scopes = Vec::new();
    if matches!(key.event, "page_view" | "session_start") {
        scopes.push("all".to_string());
    }
    if key.event == "page_view" {
        scopes.push(format!("page:{}", key.page));
        if !key.feature.is_empty() {
            scopes.push(format!("feature:{}", key.feature));
        }
    }
    scopes
}

/// Writes what is in memory, also when the server stops. What can't be written
/// is lost: it is only statistics.
pub async fn flush() {
    let Some(db) = DB.get() else {
        return;
    };
    let Waiting { counters, visits } = mem::take(&mut *waiting());

    let mut counters = counters.into_iter().map(counter_row);
    loop {
        let lines: Vec<stat::ActiveModel> = counters.by_ref().take(LINES).collect();
        if lines.is_empty() {
            break;
        }
        let written = stat::Entity::insert_many(lines)
            .on_conflict(add_to_existing())
            .exec_without_returning(db)
            .await;
        if let Err(error) = written {
            tracing::error!(%error, "télémétrie non enregistrée");
        }
    }

    let mut visits = visits.into_iter().map(visit_row);
    loop {
        let lines: Vec<visitor::ActiveModel> = visits.by_ref().take(LINES).collect();
        if lines.is_empty() {
            break;
        }
        let written = visitor::Entity::insert_many(lines)
            .on_conflict_do_nothing_on([
                visitor::Column::DateKey,
                visitor::Column::GuildId,
                visitor::Column::Scope,
                visitor::Column::VisitorHash,
            ])
            .exec_without_returning(db)
            .await;
        if let Err(error) = written {
            tracing::error!(%error, "visiteurs du dashboard non enregistrés");
        }
    }
}

fn counter_row(((date, key), (count, sum)): ((String, Key), (i64, i64))) -> stat::ActiveModel {
    let clamp_to_i32 = |value: i64| i32::try_from(value).unwrap_or(i32::MAX);
    stat::ActiveModel {
        date_key: Set(date),
        guild_id: Set(key.guild_id),
        page: Set(key.page),
        tab: Set(key.tab),
        feature: Set(key.feature),
        event: Set(key.event.to_string()),
        dimension: Set(key.dimension),
        count: Set(clamp_to_i32(count)),
        value_sum: Set(clamp_to_i32(sum)),
        updated_at: Set(now()),
        ..Default::default()
    }
}

fn visit_row(visit: Visit) -> visitor::ActiveModel {
    visitor::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        date_key: Set(visit.date),
        guild_id: Set(visit.guild_id),
        scope: Set(visit.scope),
        visitor_hash: Set(visit.visitor),
        ..Default::default()
    }
}

/// A counter the day already has grows by the new one.
fn add_to_existing() -> OnConflict {
    // Here only: its `min` would hide the one of numbers.
    use sea_query::ExprTrait;

    let sum = |column: Column| {
        Expr::col((stat::Entity, column)).add(Expr::col((Alias::new("excluded"), column)))
    };
    OnConflict::columns([
        Column::DateKey,
        Column::GuildId,
        Column::Page,
        Column::Tab,
        Column::Feature,
        Column::Event,
        Column::Dimension,
    ])
    .value(Column::Count, sum(Column::Count))
    .value(Column::ValueSum, sum(Column::ValueSum))
    .update_column(Column::UpdatedAt)
    .to_owned()
}
