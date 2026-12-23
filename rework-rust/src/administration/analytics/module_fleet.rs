//! `GET /api/admin/analytics/module-fleet`: how many servers turned each
//! module on, how many use it, and how well it runs.
use std::collections::BTreeMap;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::FromQueryResult;

use super::{Admin, Asked, UtcDays, kept_or_read, percent, rounded};
use crate::{
    common::response::Failure,
    entities::{
        guild, module_activation_stat as activation, module_performance_stat as performance,
        module_usage_stat as usage,
    },
    guild::modules::{self, MODULES},
};

/// The names the usage was first counted under, with their module's key.
const OLDER_NAMES: [(&str, &str); 12] = [
    ("codePolice", "codepolice"),
    ("translation", "translation"),
    ("sanction", "sanctions"),
    ("nicknameModeration", "nickname_moderation"),
    ("autoThread", "auto_thread"),
    ("fun", "fun"),
    ("leveling", "leveling"),
    ("ticket", "tickets"),
    ("analytics", "analytics"),
    ("tempVoice", "auto_thread"),
    ("honeypot", "auto_thread"),
    ("altAccount", "double_accounts"),
];

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    module: String,
    enabled_guilds: i64,
    activation_rate: f64,
    used_guilds: usize,
    commands: i64,
    api_calls: i64,
    events: i64,
    total_usage: i64,
    previous_usage: i64,
    /// The users of each day and each server, added up.
    user_days: i64,
    executions: i64,
    avg_execution_ms: i64,
    max_execution_ms: i64,
    errors: i64,
    error_rate: f64,
    #[serde(skip)]
    servers: HashSet<String>,
    /// The time all its runs took.
    #[serde(skip)]
    total_ms: f64,
}

/// Letters and digits only, without case nor plural.
fn bare(name: &str) -> String {
    let mut bare: String = name
        .to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    if bare.ends_with('s') {
        bare.pop();
    }
    bare
}

/// The registry's key of a counted name; an unknown one stays as it is.
fn key_of(name: &str) -> &str {
    if name == "core" {
        return name;
    }
    let trimmed = name.trim();
    if let Some(module) = modules::find(trimmed) {
        return &module.key;
    }
    if let Some((_, key)) = OLDER_NAMES.iter().find(|(older, _)| *older == trimmed) {
        return key;
    }
    let bared = bare(trimmed);
    let alike = MODULES.iter().find(|module| bare(&module.key) == bared);
    alike.map_or(name, |module| &module.key)
}

/// The modules in the order of the registry, then the names it doesn't know.
struct Rows {
    rows: Vec<Row>,
    places: HashMap<String, usize>,
}

impl Rows {
    fn new() -> Self {
        let mut rows = Self {
            rows: Vec::new(),
            places: HashMap::new(),
        };
        for module in MODULES.iter().filter(|module| !module.core) {
            rows.of(&module.key);
        }
        rows
    }

    fn of(&mut self, name: &str) -> &mut Row {
        let key = key_of(name);
        let place = match self.places.get(key) {
            Some(place) => *place,
            None => {
                self.rows.push(Row {
                    module: key.to_string(),
                    ..Row::default()
                });
                self.places.insert(key.to_string(), self.rows.len() - 1);
                self.rows.len() - 1
            }
        };
        &mut self.rows[place]
    }
}

/// The servers each name is on for.
async fn activations(db: &ADb) -> Result<Vec<(String, i64)>, DbErr> {
    activation::Entity::find()
        .select_only()
        .column(activation::Column::ModuleName)
        .column_as(activation::Column::Id.count(), "servers")
        .filter(activation::Column::Enabled.eq(true))
        .filter(activation::Column::GuildId.is_not_null())
        .group_by(activation::Column::ModuleName)
        .into_tuple()
        .all(db)
        .await
}

#[derive(FromQueryResult)]
struct Used {
    module_name: String,
    guild_id: String,
    commands: i64,
    api_calls: i64,
    events: i64,
    user_days: i64,
}

fn used_during(days: UtcDays) -> Select<usage::Entity> {
    let (first, last) = days.keys();
    usage::Entity::find()
        .filter(usage::Column::DateKey.between(first, last))
        .filter(usage::Column::GuildId.is_not_null())
        .select_only()
}

async fn used(db: &ADb, days: UtcDays) -> Result<Vec<Used>, DbErr> {
    used_during(days)
        .column_as(usage::Column::ModuleName, "module_name")
        .column_as(usage::Column::GuildId, "guild_id")
        .column_as(usage::Column::CommandExecutions.sum(), "commands")
        .column_as(usage::Column::ApiCalls.sum(), "api_calls")
        .column_as(usage::Column::EventTriggers.sum(), "events")
        .column_as(usage::Column::UniqueUsers.sum(), "user_days")
        .group_by(usage::Column::ModuleName)
        .group_by(usage::Column::GuildId)
        .into_model()
        .all(db)
        .await
}

/// Everything counted during `days`, for each value of `column`.
async fn used_by(
    db: &ADb,
    days: UtcDays,
    column: usage::Column,
) -> Result<Vec<(String, i64)>, DbErr> {
    let counts: Vec<(String, i64, i64, i64)> = used_during(days)
        .column(column)
        .column_as(usage::Column::CommandExecutions.sum(), "commands")
        .column_as(usage::Column::ApiCalls.sum(), "api_calls")
        .column_as(usage::Column::EventTriggers.sum(), "events")
        .group_by(column)
        .into_tuple()
        .all(db)
        .await?;
    let counts = counts.into_iter();
    Ok(counts
        .map(|(value, commands, api_calls, events)| (value, commands + api_calls + events))
        .collect())
}

/// The time all the runs of a day took: its mean, times its runs.
fn time_spent() -> sea_query::Expr {
    use sea_query::{Expr, ExprTrait};
    Expr::col(performance::Column::AvgExecutionTimeMs)
        .mul(Expr::col(performance::Column::TotalExecutions))
        .sum()
}

#[derive(FromQueryResult)]
struct Ran {
    module_name: String,
    executions: i64,
    total_ms: f64,
    longest_ms: f64,
    errors: i64,
}

async fn ran(db: &ADb, days: UtcDays) -> Result<Vec<Ran>, DbErr> {
    let (first, last) = days.keys();
    performance::Entity::find()
        .select_only()
        .column_as(performance::Column::ModuleName, "module_name")
        .column_as(performance::Column::TotalExecutions.sum(), "executions")
        .column_as(time_spent(), "total_ms")
        .column_as(performance::Column::MaxExecutionTimeMs.max(), "longest_ms")
        .column_as(performance::Column::ErrorCount.sum(), "errors")
        .filter(performance::Column::DateKey.between(first, last))
        .filter(performance::Column::GuildId.is_not_null())
        .group_by(performance::Column::ModuleName)
        .into_model()
        .all(db)
        .await
}

async fn fleet(db: &ADb, days: UtcDays) -> Result<Value, DbErr> {
    let (servers, activations, used, before, ran, daily) = tokio::try_join!(
        guild::Entity::find().count(db),
        activations(db),
        used(db, days),
        used_by(db, days.before(), usage::Column::ModuleName),
        ran(db, days),
        used_by(db, days, usage::Column::DateKey),
    )?;
    let servers = servers as i64;

    let mut rows = Rows::new();
    // Two older names may mean the same module: the larger count is kept, not
    // to count the same servers twice.
    for (name, count) in &activations {
        let row = rows.of(name);
        row.enabled_guilds = row.enabled_guilds.max(*count);
    }
    for used in used {
        let row = rows.of(&used.module_name);
        row.commands += used.commands;
        row.api_calls += used.api_calls;
        row.events += used.events;
        row.user_days += used.user_days;
        row.servers.insert(used.guild_id);
    }
    for (name, count) in &before {
        rows.of(name).previous_usage += count;
    }
    for ran in &ran {
        let row = rows.of(&ran.module_name);
        row.executions += ran.executions;
        row.total_ms += ran.total_ms;
        row.max_execution_ms = row.max_execution_ms.max(rounded(ran.longest_ms) as i64);
        row.errors += ran.errors;
    }

    let mut rows = rows.rows;
    for row in &mut rows {
        row.activation_rate = percent(row.enabled_guilds, servers);
        row.used_guilds = row.servers.len();
        row.total_usage = row.commands + row.api_calls + row.events;
        if row.executions > 0 {
            row.avg_execution_ms = rounded(row.total_ms / row.executions as f64) as i64;
        }
        row.error_rate = percent(row.errors, row.executions);
    }
    rows.sort_by_key(|row| std::cmp::Reverse((row.total_usage, row.enabled_guilds)));

    let daily: BTreeMap<String, i64> = daily.into_iter().collect();
    let daily: Vec<Value> = days
        .each()
        .map(|day| {
            let count = daily.get(&day).copied().unwrap_or(0);
            json!({ "dateKey": day, "usage": count })
        })
        .collect();
    let (first, last) = days.keys();
    Ok(json!({
        "from": first,
        "to": last,
        "totalGuilds": servers,
        "modules": rows,
        "daily": daily,
    }))
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let days = UtcDays::asked(&asked);
    let (first, last) = days.keys();
    let key = format!("admin:module-fleet:{first}:{last}");
    kept_or_read(&engine, &key, fleet(&engine.db, days)).await
}
