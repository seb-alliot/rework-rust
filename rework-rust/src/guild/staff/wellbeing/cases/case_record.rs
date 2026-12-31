//! A case of the cell, as the writes about it find it and mark it, and its
//! history.
use runique::{
    prelude::{serde_json::json, *},
    sea_orm::{
        ActiveModelTrait, DatabaseTransaction, DerivePartialModel, IntoActiveModel,
        TransactionTrait,
    },
};

use crate::{Cell, Place};
use base_database::db::now;
use base_security::crypto::sha256_hex;
use base_web::response::Failure;
use base_writing::{format::iso_date, sent_values::Filled};
use entities_support::{wellbeing_case as case, wellbeing_case_event as event};

/// What a note, a document or a task of the case `id` is sealed with.
pub fn context(id: &str) -> String {
    format!("case:{id}")
}

pub fn not_found() -> Failure {
    Failure::unknown("api.wellbeing_case_not_found")
}

/// What the writes check of a case before they change it: never what it holds.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "case::Entity")]
pub struct LockedCase {
    pub subject_user_id: Option<String>,
    pub status: String,
    pub tracking_code_hash: Option<String>,
}

/// The case `id`, when the member may know of it. Locked until the end of
/// `transaction`: two writes at once don't start from the same history.
pub async fn locked(
    transaction: &DatabaseTransaction,
    cell: &Cell,
    id: &str,
) -> Result<LockedCase, Failure> {
    case::Entity::find_by_id(id)
        .filter(cell.visible_cases())
        .lock_exclusive()
        .into_partial_model::<LockedCase>()
        .one(transaction)
        .await?
        .ok_or_else(not_found)
}

/// The case `id` as a whole, at `place`, locked in the same way.
pub async fn locked_whole(
    transaction: &DatabaseTransaction,
    cell: &Cell,
    id: &str,
    place: Place,
) -> Result<case::Model, Failure> {
    case::Entity::find_by_id(id)
        .filter(cell.cases_in(place))
        .lock_exclusive()
        .one(transaction)
        .await?
        .ok_or_else(|| match place {
            Place::Desk => not_found(),
            Place::Bin => Failure::unknown("api.wellbeing_case_not_in_bin"),
        })
}

/// Says the cell just worked on the case.
pub async fn mark_case_active(transaction: &DatabaseTransaction, id: &str) -> Result<(), DbErr> {
    let worked_on = case::ActiveModel {
        id: Set(id.to_owned()),
        last_activity_at: Set(now()),
        ..Default::default()
    };
    worked_on.update(transaction).await?;
    Ok(())
}

/// Who writes in the history of a case.
#[derive(Clone, Copy)]
pub struct Author<'a> {
    /// `None` for who reported it without their name, and for the bot.
    pub id: Option<&'a str>,
    pub name: &'a str,
}

impl<'a> From<&'a Cell> for Author<'a> {
    fn from(cell: &'a Cell) -> Self {
        Self {
            id: Some(cell.user_id()),
            name: cell.user_name(),
        }
    }
}

/// Something done on a case: its kind, and the value it leaves.
pub type Done<'a> = (&'a str, Option<&'a str>);

/// The same with the value it replaces, second.
pub type Changed = (&'static str, Option<String>, Option<String>);

/// Adds to the history of a case already [`locked`]. Each line carries the
/// digest of the one before: a line changed or removed by hand shows.
pub async fn add_events(
    transaction: &DatabaseTransaction,
    cell: &Cell,
    case_id: &str,
    done: &[Done<'_>],
) -> Result<(), DbErr> {
    add_events_by(transaction, cell.into(), case_id, done).await
}

/// [`add_events`], for what isn't done from the page of the cell.
pub async fn add_events_by(
    transaction: &DatabaseTransaction,
    author: Author<'_>,
    case_id: &str,
    done: &[Done<'_>],
) -> Result<(), DbErr> {
    let done = done.iter().map(|(kind, to)| (*kind, None, *to));
    write_down(transaction, author, case_id, done.collect()).await
}

/// Writes one line in the history of a case, and nothing else.
pub async fn note_alone(
    db: &ADb,
    author: Author<'_>,
    case_id: &str,
    done: Done<'_>,
) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    let known = case::Entity::find_by_id(case_id)
        .select_only()
        .column(case::Column::Id)
        .lock_exclusive()
        .into_tuple::<String>()
        .one(&transaction)
        .await?;
    if known.is_none() {
        return Ok(());
    }
    add_events_by(&transaction, author, case_id, &[done]).await?;
    transaction.commit().await
}

/// The same for what replaces a value.
pub async fn add_changes(
    transaction: &DatabaseTransaction,
    cell: &Cell,
    case_id: &str,
    changes: &[Changed],
) -> Result<(), DbErr> {
    let changes = changes
        .iter()
        .map(|(kind, from, to)| (*kind, from.as_deref(), to.as_deref()));
    write_down(transaction, cell.into(), case_id, changes.collect()).await
}

type Line<'a> = (&'a str, Option<&'a str>, Option<&'a str>);

async fn write_down(
    transaction: &DatabaseTransaction,
    author: Author<'_>,
    case_id: &str,
    done: Vec<Line<'_>>,
) -> Result<(), DbErr> {
    if done.is_empty() {
        return Ok(());
    }
    let last = search!(event::Entity => CaseId eq case_id, desc CreatedAt, desc Id)
        .into_select()
        .select_only()
        .columns([event::Column::Hash, event::Column::CreatedAt])
        .into_tuple::<(Option<String>, NaiveDateTime)>()
        .one(transaction)
        .await?;
    let (mut previous, last_at) = last.map_or((None, 0), |(hash, at)| {
        (hash, at.and_utc().timestamp_millis())
    });
    // Always later than the line before: they are read again in that order.
    let first_at = Ord::max(Utc::now().timestamp_millis(), last_at + 1);

    let mut lines = Vec::with_capacity(done.len());
    for (at, (kind, from, to)) in (first_at..).zip(done) {
        let filled = |value: Option<&str>| {
            value
                .filter(|value| !value.is_empty())
                .map(ToOwned::to_owned)
        };
        let mut line = event::Model {
            id: Uuid::now_v7().to_string(),
            case_id: case_id.to_owned(),
            kind: kind.to_owned(),
            actor_id: author.id.map(ToOwned::to_owned),
            actor_name: author.name.to_owned(),
            from_value: filled(from),
            to_value: filled(to),
            created_at: DateTime::from_timestamp_millis(at).map_or_else(now, |at| at.naive_utc()),
            hash: None,
        };
        line.hash = Some(digest(previous.as_deref(), &line));
        previous.clone_from(&line.hash);
        lines.push(line.into_active_model().reset_all());
    }
    event::Entity::insert_many(lines)
        .exec_without_returning(transaction)
        .await?;
    Ok(())
}

/// The digest of a line of the history, bound to the one before.
// Bot: wellbeingCasePolicy.ts, `caseEventHash`.
fn digest(previous: Option<&str>, line: &event::Model) -> String {
    let hashed = json!([
        previous.unwrap_or_default(),
        line.case_id,
        line.kind,
        line.actor_id.as_deref().unwrap_or_default(),
        line.actor_name,
        line.from_value.as_deref().unwrap_or_default(),
        line.to_value.as_deref().unwrap_or_default(),
        iso_date(&line.created_at),
    ]);
    sha256_hex(&hashed.to_string())
}

/// Whether the history of a case, the oldest line first, is as the cell wrote it. The
/// lines from before the digests are only taken at its start: `partial` then says that
/// what follows alone is certain.
pub fn integrity(lines: &[event::Model]) -> &'static str {
    let mut previous: Option<&str> = None;
    let mut has_unsigned = false;
    for line in lines {
        let Some(hash) = line.hash.filled() else {
            if previous.is_some() {
                return "broken";
            }
            has_unsigned = true;
            continue;
        };
        if digest(previous, line) != hash {
            return "broken";
        }
        previous = Some(hash);
    }
    if has_unsigned { "partial" } else { "ok" }
}
