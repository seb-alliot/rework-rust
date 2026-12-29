//! Who opened what: each opening is written in the history of the case, and someone who
//! opens many in a short time is pointed out to the cell.
// Bot: wellbeingShared.ts, `checkUnusualAccess`.
use std::{
    sync::{LazyLock, Mutex, PoisonError},
    time::{Duration, Instant},
};

use runique::chrono::TimeDelta;
use runique::sea_orm::{QueryTrait, TransactionTrait};
use runique::{prelude::*, utils::aliases::ADb};

use super::case_record::add_events;
use crate::{Cell, alerts};
use base_database::db::now;
use base_web::limits::rate_limiter;
use entities_support::{wellbeing_case as case, wellbeing_case_event as event};

/// What the history of a case says of a reading.
const VIEWED: &str = "VIEWED";
/// Someone who opens a case again within this many minutes isn't written twice.
const SAME_VIEW: i64 = 15;
/// From this many cases and files opened within [`WATCHED_MINUTES`], the cell is told.
const TOO_MANY: usize = 10;
const WATCHED_MINUTES: u64 = 10;

/// When each member last opened files, by server and by member: a file has no history,
/// unlike a case.
static FILES: LazyLock<Mutex<HashMap<String, Vec<Instant>>>> = LazyLock::new(Mutex::default);

/// The cell is told of the same member once an hour.
static TOLD: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(1, 60 * 60));

/// Writes in the history of the case that the member opened it, unless they just did:
/// `seen_as` says so of who isn't in the cell. Whether it was written.
pub(super) async fn viewed(
    db: &ADb,
    cell: &Cell,
    case_id: &str,
    seen_as: Option<&str>,
) -> Result<bool, DbErr> {
    let transaction = db.begin().await?;
    // Locked: two readings at once would both be written, from the same line.
    case::Entity::find_by_id(case_id)
        .select_only()
        .column(case::Column::Id)
        .lock_exclusive()
        .into_tuple::<String>()
        .one(&transaction)
        .await?;
    let lately = search!(event::Entity =>
        CaseId eq case_id,
        Kind eq VIEWED,
        ActorId eq cell.user_id(),
        CreatedAt gt now() - TimeDelta::minutes(SAME_VIEW))
    .into_select()
    .count(&transaction)
    .await?;
    if lately > 0 {
        return Ok(false);
    }
    add_events(&transaction, cell, case_id, &[(VIEWED, seen_as)]).await?;
    transaction.commit().await?;
    Ok(true)
}

/// Counts a file the member just opened.
pub fn file_opened(cell: &Cell) {
    let mut files = FILES.lock().unwrap_or_else(PoisonError::into_inner);
    // Only the last minutes count: the rest is forgotten.
    files.retain(|_, opened| {
        opened.retain(is_recent);
        !opened.is_empty()
    });
    files.entry(key(cell)).or_default().push(Instant::now());
}

fn files_opened(cell: &Cell) -> usize {
    let files = FILES.lock().unwrap_or_else(PoisonError::into_inner);
    let opened = files.get(&key(cell));
    opened.map_or(0, |opened| opened.iter().filter(|at| is_recent(at)).count())
}

fn is_recent(at: &Instant) -> bool {
    at.elapsed() <= Duration::from_secs(WATCHED_MINUTES * 60)
}

fn key(cell: &Cell) -> String {
    format!("{}:{}", cell.guild_id(), cell.user_id())
}

/// Tells the cell when the member opened many cases and files lately: a stolen account,
/// or curiosity.
pub async fn watch(engine: &AEngine, cell: &Cell) -> Result<(), DbErr> {
    let of_server = case::Entity::find()
        .select_only()
        .column(case::Column::Id)
        .filter(case::Column::GuildId.eq(cell.guild_id()))
        .into_query();
    let since = now() - TimeDelta::minutes(WATCHED_MINUTES as i64);
    let cases = event::Entity::find()
        .filter(event::Column::Kind.eq(VIEWED))
        .filter(event::Column::ActorId.eq(cell.user_id()))
        .filter(event::Column::CreatedAt.gte(since))
        .filter(event::Column::CaseId.in_subquery(of_server))
        .count(&engine.db)
        .await?;
    let opened = cases as usize + files_opened(cell);
    if opened < TOO_MANY || !TOLD.is_allowed(&key(cell)) {
        return Ok(());
    }
    let details = format!(
        "Consultation inhabituelle : {opened} dossiers ou fiches ouverts en {WATCHED_MINUTES} minutes."
    );
    let action = "Consultation Cellule de suivi";
    cell.noted(engine, "Sécurité", action, &details).await;
    let values = [
        ("actor", alerts::mention(cell.user_id())),
        ("count", opened.to_string()),
        ("minutes", WATCHED_MINUTES.to_string()),
    ];
    let values = values
        .each_ref()
        .map(|(name, value)| (*name, value.as_str()));
    let text = alerts::text_of("alert_unusual_access", &values);
    cell.tell(&engine.db, alerts::UNUSUAL_ACCESS, text, Vec::new());
    Ok(())
}
