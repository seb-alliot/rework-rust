//! What each command leaves in the database: its line in the journal, how often it is
//! used, how long it takes. Added up in memory, as nobody waits for it.
use std::{
    hash::Hash,
    mem,
    sync::{Mutex, MutexGuard, PoisonError},
};

use runique::prelude::*;
use sea_query::{Alias, CaseStatement, Func, OnConflict};

use super::command_call::CommandCall;
use base_bot::told::live_updates;
use base_database::db::now;
use base_discord::server_content::server;
use entities_measures::{
    command_usage_daily_stat as daily, dashboard_command_usage as usage,
    module_performance_stat as speed, module_usage_stat as module_use,
};
use entities_servers::{guild, member_profile};
use entities_settings::dashboard_audit_log as journal;

/// The module of the commands that have none.
const NO_MODULE: &str = "core";
const JOURNAL_PERIOD: Duration = Duration::from_secs(5);
const COUNTS_PERIOD: Duration = Duration::from_secs(60);
/// The most lines in one query.
const LINES: usize = 500;
/// Past it, a new member of the day isn't told from one already seen.
const MOST_SEEN: usize = 200_000;
/// Ten minutes: a longer command is one that got stuck.
const LONGEST_MS: i32 = 600_000;

#[derive(Default)]
struct Waiting {
    journal: Vec<journal::ActiveModel>,
    /// By server (`DM` without one), command and member.
    uses: HashMap<(String, String, String), i32>,
    /// By server, day, command with its subcommand, and member.
    days: HashMap<(String, String, String, String), Day>,
    /// By server, module and day.
    modules: HashMap<(String, String, String), Module>,
    /// The members who did something, by server.
    gestures: HashMap<(String, String), i32>,
    seen: Seen,
}

#[derive(Default)]
struct Day {
    uses: i32,
    errors: i32,
    total_ms: i32,
}

/// How a module answered.
#[derive(Default)]
struct Module {
    runs: i32,
    errors: i32,
    total_ms: f64,
    longest_ms: f64,
    shortest_ms: Option<f64>,
    /// Counted only where the server lets its members be counted.
    counted_runs: i32,
    new_members: i32,
}

/// Who used which module today.
#[derive(Default)]
struct Seen {
    day: String,
    members: HashSet<(String, String, String)>,
}

static WAITING: LazyLock<Mutex<Waiting>> = LazyLock::new(Mutex::default);

fn waiting() -> MutexGuard<'static, Waiting> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Writes what waits, from now on.
pub fn keep_writing(db: &ADb) {
    let journal_db = db.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(JOURNAL_PERIOD).await;
            write_journal(&journal_db).await;
        }
    });
    let db = db.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(COUNTS_PERIOD).await;
            write_counts(&db).await;
        }
    });
}

/// Writes all that waits, when the bot stops.
pub async fn flush(db: &ADb) {
    tokio::join!(write_journal(db), write_counts(db));
}

/// The server and the member of a call that may be counted: not a robot, on a server
/// that lets its members be counted.
fn counted(call: &CommandCall) -> Option<(&String, &String)> {
    let settings = call.settings.as_ref()?;
    (settings.analytics_enabled && !call.user.bot).then_some(())?;
    Some((call.guild_id.as_ref()?, &call.user_id))
}

/// Someone who asks something of the bot is there, even if they never write.
pub fn count_gesture(call: &CommandCall) {
    if let Some((guild_id, user_id)) = counted(call) {
        let key = (guild_id.clone(), user_id.clone());
        *waiting().gestures.entry(key).or_default() += 1;
    }
}

/// Notes the command in the journal of its server.
pub async fn note(call: &CommandCall) {
    let (Some(guild_id), Some(_)) = (&call.guild_id, &call.settings) else {
        return;
    };
    let name = &call.command.name;
    let server = server::server(guild_id).await.ok();
    let context = server
        .as_deref()
        .and_then(Option::as_ref)
        .map_or_else(|| "Discord".to_string(), |server| server.name.clone());
    let arguments = call.arguments();
    let mut details = format!("Commande slash /{name} exécutée.");
    if !arguments.is_empty() {
        details.push_str(" Arguments: ");
        details.push_str(&arguments);
    }
    waiting().journal.push(journal::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id.clone()),
        channel_id: Set(call.channel_ids.first().cloned()),
        user: Set(format!("{} (<@{}>)", call.user_tag(), call.user_id)),
        action: Set(format!("Commande /{name}")),
        context: Set(context),
        module: Set("Commandes".to_string()),
        event_type: Set("Discord".to_string()),
        details: Set(details),
        date_iso: Set(now()),
        ..Default::default()
    });
}

/// Counts a command that ended well.
pub fn count_use(call: &CommandCall) {
    let guild_id = call.guild_id.clone().unwrap_or_else(|| "DM".to_string());
    let key = (guild_id, call.command.name.clone(), call.user_id.clone());
    *waiting().uses.entry(key).or_default() += 1;
}

/// Counts a command that ran, well or not, for itself and for its module.
pub fn count_run(call: &CommandCall, module: Option<&str>, took: Duration, is_done: bool) {
    let (Some(guild_id), Some(_)) = (&call.guild_id, &call.settings) else {
        return;
    };
    let ms = i32::try_from(took.as_millis()).unwrap_or(i32::MAX);
    let errors = i32::from(!is_done);
    let today = Utc::now().format("%Y-%m-%d").to_string();
    let module = module.unwrap_or(NO_MODULE).to_string();
    let counted = counted(call);

    let mut waiting = waiting();
    if let Some((_, user_id)) = counted {
        let key = (
            guild_id.clone(),
            today.clone(),
            call.label(),
            user_id.clone(),
        );
        let day = waiting.days.entry(key).or_default();
        day.uses += 1;
        day.errors += errors;
        day.total_ms = day.total_ms.saturating_add(ms.min(LONGEST_MS));
    }
    let is_new = counted.is_some_and(|(_, user_id)| {
        let member = (guild_id.clone(), module.clone(), user_id.clone());
        waiting.seen.is_new(&today, member)
    });
    let key = (guild_id.clone(), module, today);
    let line = waiting.modules.entry(key).or_default();
    let ms = f64::from(ms);
    line.runs += 1;
    line.errors += errors;
    line.total_ms += ms;
    line.longest_ms = line.longest_ms.max(ms);
    line.shortest_ms = Some(line.shortest_ms.map_or(ms, |shortest| shortest.min(ms)));
    line.counted_runs += i32::from(
        call.settings
            .as_ref()
            .is_some_and(|settings| settings.analytics_enabled),
    );
    line.new_members += i32::from(is_new);
}

impl Seen {
    fn is_new(&mut self, today: &str, member: (String, String, String)) -> bool {
        if self.day != today {
            self.members.clear();
            self.day = today.to_string();
        }
        self.members.len() < MOST_SEEN && self.members.insert(member)
    }
}

async fn write_journal(db: &ADb) {
    let lines = mem::take(&mut waiting().journal);
    let servers: HashSet<String> = lines
        .iter()
        .filter_map(|line| line.guild_id.try_as_ref().cloned())
        .collect();
    write(db, lines, None).await;
    for guild_id in servers {
        live_updates::tell_pages(&guild_id, live_updates::AUDIT_LOGS);
    }
}

async fn write_counts(db: &ADb) {
    let Waiting {
        uses,
        mut days,
        mut modules,
        gestures,
        ..
    } = {
        let mut waiting = waiting();
        // Neither the journal, written more often, nor who was seen today.
        Waiting {
            uses: mem::take(&mut waiting.uses),
            days: mem::take(&mut waiting.days),
            modules: mem::take(&mut waiting.modules),
            gestures: mem::take(&mut waiting.gestures),
            ..Waiting::default()
        }
    };
    // A server erased meanwhile would have all the lines written with its own refused.
    let asked = days
        .keys()
        .map(|(guild_id, ..)| guild_id)
        .chain(modules.keys().map(|(guild_id, ..)| guild_id));
    match known_among(db, asked.collect()).await {
        Ok(known) => {
            days.retain(|(guild_id, ..), _| known.contains(guild_id));
            modules.retain(|(guild_id, ..), _| known.contains(guild_id));
        }
        Err(error) => tracing::warn!(%error, "serveurs des statistiques non vérifiés"),
    }

    let uses: Vec<usage::ActiveModel> = uses.into_iter().map(use_row).collect();
    let days: Vec<daily::ActiveModel> = days.into_iter().map(day_row).collect();
    let used: Vec<module_use::ActiveModel> = modules.iter().filter_map(module_use_row).collect();
    let speeds: Vec<speed::ActiveModel> = modules.into_iter().map(speed_row).collect();
    tokio::join!(
        write(db, uses, Some(more_uses())),
        write(db, days, Some(more_of_the_day())),
        write(db, used, Some(more_of_the_module())),
        write(db, speeds, Some(mean_of_both())),
        write_gestures(db, gestures),
    );
}

async fn known_among(db: &ADb, ids: HashSet<&String>) -> Result<HashSet<String>, DbErr> {
    if ids.is_empty() {
        return Ok(HashSet::new());
    }
    let known = guild::Entity::find()
        .select_only()
        .column(guild::Column::Id)
        .filter(guild::Column::Id.is_in(ids))
        .into_tuple::<String>()
        .all(db)
        .await?;
    Ok(known.into_iter().collect())
}

/// Writes `lines` by parts, those already there changed as `on_conflict` says. What can't
/// be written is lost: it is only statistics.
async fn write<A: ActiveModelTrait + Send>(
    db: &ADb,
    lines: Vec<A>,
    on_conflict: Option<OnConflict>,
) {
    let mut lines = lines.into_iter();
    loop {
        let part: Vec<A> = lines.by_ref().take(LINES).collect();
        if part.is_empty() {
            return;
        }
        let mut insert = A::Entity::insert_many(part);
        if let Some(on_conflict) = &on_conflict {
            insert = insert.on_conflict(on_conflict.clone());
        }
        if let Err(error) = insert.exec_without_returning(db).await {
            tracing::error!(%error, "suivi des commandes non enregistré");
        }
    }
}

/// One write for all the members of a server who did as many things.
async fn write_gestures(db: &ADb, gestures: HashMap<(String, String), i32>) {
    use sea_query::ExprTrait;

    for ((guild_id, count), user_ids) in grouped(gestures) {
        let written = member_profile::Entity::update_many()
            .col_expr(
                member_profile::Column::InteractionCount,
                Expr::col(member_profile::Column::InteractionCount).add(count),
            )
            .col_expr(member_profile::Column::UpdatedAt, Expr::value(now()))
            .filter(ColumnTrait::eq(
                &member_profile::Column::GuildId,
                guild_id.as_str(),
            ))
            .filter(ColumnTrait::is_in(
                &member_profile::Column::UserId,
                user_ids,
            ))
            .exec(db)
            .await;
        if let Err(error) = written {
            tracing::error!(%error, guild_id, "activité des membres non enregistrée");
        }
    }
}

fn grouped<A: Eq + Hash, B, C: Eq + Hash>(
    counts: impl IntoIterator<Item = ((A, B), C)>,
) -> HashMap<(A, C), Vec<B>> {
    let mut groups: HashMap<(A, C), Vec<B>> = HashMap::new();
    for ((server, member), count) in counts {
        groups.entry((server, count)).or_default().push(member);
    }
    groups
}

fn use_row(
    ((guild_id, command_name, user_id), count): ((String, String, String), i32),
) -> usage::ActiveModel {
    usage::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id),
        command_name: Set(command_name),
        user_id: Set(Some(user_id)),
        count: Set(count),
        last_used_at: Set(now()),
    }
}

fn day_row(
    ((guild_id, date_key, command_name, user_id), day): ((String, String, String, String), Day),
) -> daily::ActiveModel {
    daily::ActiveModel {
        guild_id: Set(guild_id),
        date_key: Set(date_key),
        command_name: Set(command_name),
        user_id: Set(user_id),
        uses: Set(day.uses),
        errors: Set(day.errors),
        total_ms: Set(day.total_ms),
        updated_at: Set(now()),
        ..Default::default()
    }
}

fn module_use_row(
    ((guild_id, module_name, date_key), line): (&(String, String, String), &Module),
) -> Option<module_use::ActiveModel> {
    (line.counted_runs > 0).then(|| module_use::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(Some(guild_id.clone())),
        module_name: Set(module_name.clone()),
        date_key: Set(date_key.clone()),
        command_executions: Set(line.counted_runs),
        unique_users: Set(line.new_members),
        updated_at: Set(now()),
        ..Default::default()
    })
}

fn speed_row(
    ((guild_id, module_name, date_key), line): ((String, String, String), Module),
) -> speed::ActiveModel {
    let runs = f64::from(line.runs);
    let rate = |count: i32| f64::from(count) / runs * 100.0;
    let successes = line.runs - line.errors;
    speed::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(Some(guild_id)),
        module_name: Set(module_name),
        date_key: Set(date_key),
        total_executions: Set(line.runs),
        avg_execution_time_ms: Set(line.total_ms / runs),
        max_execution_time_ms: Set(line.longest_ms),
        min_execution_time_ms: Set(line.shortest_ms.unwrap_or(0.0)),
        error_count: Set(line.errors),
        error_rate: Set(rate(line.errors)),
        success_count: Set(successes),
        success_rate: Set(rate(successes)),
        updated_at: Set(now()),
        ..Default::default()
    }
}

/// The value the line already there has in `column`, and the one being written.
fn both<C: ColumnTrait>(column: C) -> (Expr, Expr) {
    let there = Expr::col(column.as_column_ref());
    let written = Expr::col((Alias::new("excluded"), column));
    (there, written)
}

/// The two added up.
fn sum<C: ColumnTrait>(column: C) -> Expr {
    use sea_query::ExprTrait;

    let (there, written) = both(column);
    there.add(written)
}

fn more_uses() -> OnConflict {
    use usage::Column;

    OnConflict::columns([Column::GuildId, Column::CommandName, Column::UserId])
        .value(Column::Count, sum(Column::Count))
        .update_column(Column::LastUsedAt)
        .to_owned()
}

fn more_of_the_day() -> OnConflict {
    use daily::Column;

    OnConflict::columns([
        Column::GuildId,
        Column::DateKey,
        Column::CommandName,
        Column::UserId,
    ])
    .value(Column::Uses, sum(Column::Uses))
    .value(Column::Errors, sum(Column::Errors))
    .value(Column::TotalMs, sum(Column::TotalMs))
    .update_column(Column::UpdatedAt)
    .to_owned()
}

fn more_of_the_module() -> OnConflict {
    use module_use::Column;

    OnConflict::columns([Column::GuildId, Column::ModuleName, Column::DateKey])
        .value(Column::CommandExecutions, sum(Column::CommandExecutions))
        .value(Column::UniqueUsers, sum(Column::UniqueUsers))
        .update_column(Column::UpdatedAt)
        .to_owned()
}

/// The means weigh what each line counted.
fn mean_of_both() -> OnConflict {
    use sea_query::ExprTrait;
    use speed::Column;

    let (runs_there, runs_written) = both(Column::TotalExecutions);
    let (mean_there, mean_written) = both(Column::AvgExecutionTimeMs);
    let total = mean_there
        .mul(runs_there.clone())
        .add(mean_written.mul(runs_written));
    let (longest_there, longest_written) = both(Column::MaxExecutionTimeMs);
    let (shortest_there, shortest_written) = both(Column::MinExecutionTimeMs);
    // A line that never counted anything says zero, which isn't its shortest run.
    let shortest = CaseStatement::new()
        .case(runs_there.eq(0), shortest_written.clone())
        .finally(Func::least([shortest_there, shortest_written]));
    let rate = |column: Column| {
        Expr::value(100.0)
            .mul(sum(column))
            .div(sum(Column::TotalExecutions))
    };
    OnConflict::columns([Column::GuildId, Column::ModuleName, Column::DateKey])
        .value(
            Column::AvgExecutionTimeMs,
            total.div(sum(Column::TotalExecutions)),
        )
        .value(
            Column::MaxExecutionTimeMs,
            Func::greatest([longest_there, longest_written]),
        )
        .value(Column::MinExecutionTimeMs, shortest)
        .value(Column::TotalExecutions, sum(Column::TotalExecutions))
        .value(Column::ErrorCount, sum(Column::ErrorCount))
        .value(Column::SuccessCount, sum(Column::SuccessCount))
        .value(Column::ErrorRate, rate(Column::ErrorCount))
        .value(Column::SuccessRate, rate(Column::SuccessCount))
        .update_column(Column::UpdatedAt)
        .to_owned()
}
