//! `GET /api/admin/analytics/module-fleet`: how many servers turned each
//! module on, how many use it, and how well it runs.
mod module_use;

use runique::prelude::Serialize;
use std::collections::BTreeMap;

use runique::{prelude::*, utils::aliases::ADb};

use super::{Admin, Asked, UtcDays, kept_or_read, percent, rounded};
use base_web::response::Failure;
use entities_measures::module_usage_stat as usage;
use entities_servers::guild;
use guild_core::modules::{self, MODULES};
use module_use::{activations, module_runs, used, used_by};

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
pub struct Row {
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
fn comparable_name(name: &str) -> String {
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
    let bared = comparable_name(trimmed);
    let alike = MODULES
        .iter()
        .find(|module| comparable_name(&module.key) == bared);
    alike.map_or(name, |module| &module.key)
}

/// The modules in the order of the registry, then the names it doesn't know.
struct Rows {
    rows: Vec<Row>,
    /// The place of the names already met: one comes back for each server.
    met: HashMap<String, usize>,
    places: HashMap<String, usize>,
}

impl Rows {
    fn new() -> Self {
        let mut rows = Self {
            rows: Vec::new(),
            met: HashMap::new(),
            places: HashMap::new(),
        };
        for module in MODULES.iter().filter(|module| !module.core) {
            rows.of(&module.key);
        }
        rows
    }

    fn of(&mut self, name: &str) -> &mut Row {
        if let Some(place) = self.met.get(name) {
            return &mut self.rows[*place];
        }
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
        self.met.insert(name.to_string(), place);
        &mut self.rows[place]
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownFleet {
    pub from: String,
    pub to: String,
    pub total_guilds: i64,
    pub modules: Vec<Row>,
    pub daily: Vec<DayOfModules>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayOfModules {
    pub date_key: String,
    pub usage: i64,
}

async fn fleet(db: &ADb, days: UtcDays) -> Result<ShownFleet, DbErr> {
    let (servers, activations, used, before, ran, daily) = tokio::try_join!(
        search!(guild::Entity).count(db),
        activations(db),
        used(db, days),
        used_by(db, days.before(), usage::Column::ModuleName),
        module_runs(db, days),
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
    let daily: Vec<_> = days
        .each()
        .map(|day| {
            let count = daily.get(&day).copied().unwrap_or(0);
            DayOfModules {
                date_key: day,
                usage: count,
            }
        })
        .collect();
    let (first, last) = days.keys();
    Ok(ShownFleet {
        from: first,
        to: last,
        total_guilds: servers,
        modules: rows,
        daily,
    })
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
