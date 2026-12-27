//! A case of the cell, as the writes about it find it, mark it and give it
//! back.
use runique::prelude::serde_json::json;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{DatabaseTransaction, DerivePartialModel};

use super::shown_case::{ShownCase, ShownDocument, ShownEvent, ShownMessage, ShownNote, ShownTask};
use crate::{Cell, refused};
use base_database::db::now;
use base_security::crypto::sha256_hex;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_support::{
    wellbeing_case as case, wellbeing_case_attachment as attachment, wellbeing_case_event as event,
    wellbeing_case_note as note, wellbeing_case_task as task,
    wellbeing_reporter_message as message,
};

/// What a note, a document or a task of the case `id` is sealed with.
pub fn context(id: &str) -> String {
    format!("case:{id}")
}

pub fn not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.wellbeing_case_not_found")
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

/// Something done on a case: its kind, and the value it leaves.
pub type Done<'a> = (&'a str, Option<&'a str>);

/// Adds to the history of a case already [`locked`]. Each line carries the
/// digest of the one before: a line changed or removed by hand shows.
pub async fn add_events(
    transaction: &DatabaseTransaction,
    cell: &Cell,
    case_id: &str,
    done: &[Done<'_>],
) -> Result<(), DbErr> {
    if done.is_empty() {
        return Ok(());
    }
    let last = event::Entity::find()
        .select_only()
        .columns([event::Column::Hash, event::Column::CreatedAt])
        .filter(event::Column::CaseId.eq(case_id))
        .order_by_desc(event::Column::CreatedAt)
        .order_by_desc(event::Column::Id)
        .into_tuple::<(Option<String>, NaiveDateTime)>()
        .one(transaction)
        .await?;
    let (mut previous, last_at) = last.map_or((None, 0), |(hash, at)| {
        (hash, at.and_utc().timestamp_millis())
    });
    // Always later than the line before: they are read again in that order.
    let first_at = Ord::max(Utc::now().timestamp_millis(), last_at + 1);

    let mut lines = Vec::with_capacity(done.len());
    for (at, (kind, to)) in (first_at..).zip(done) {
        let at = DateTime::from_timestamp_millis(at).map_or_else(now, |at| at.naive_utc());
        let to = to.unwrap_or_default();
        let hashed = json!([
            previous.as_deref().unwrap_or_default(),
            case_id,
            kind,
            cell.user_id(),
            cell.user_name(),
            "",
            to,
            iso_date(&at),
        ]);
        let hash = sha256_hex(&hashed.to_string());
        lines.push(event::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            case_id: Set(case_id.to_owned()),
            kind: Set((*kind).to_owned()),
            actor_id: Set(Some(cell.user_id().to_owned())),
            actor_name: Set(cell.user_name().to_owned()),
            from_value: Set(None),
            to_value: Set((!to.is_empty()).then(|| to.to_owned())),
            created_at: Set(at),
            hash: Set(Some(hash.clone())),
        });
        previous = Some(hash);
    }
    event::Entity::insert_many(lines)
        .exec_without_returning(transaction)
        .await?;
    Ok(())
}

/// Answers with the case and everything it holds, readable. `added`: how many tasks a
/// plan just put in it.
pub async fn case_answer(
    db: &ADb,
    id: &str,
    status: StatusCode,
    added: Option<usize>,
) -> Result<Response, Failure> {
    let notes = note::Entity::find()
        .filter(note::Column::CaseId.eq(id))
        .order_by_asc(note::Column::CreatedAt)
        .all(db);
    let events = event::Entity::find()
        .filter(event::Column::CaseId.eq(id))
        .order_by_asc(event::Column::CreatedAt)
        .all(db);
    let attachments = attachment::Entity::find()
        .filter(attachment::Column::CaseId.eq(id))
        .order_by_asc(attachment::Column::CreatedAt)
        .all(db);
    let tasks = task::Entity::find()
        .filter(task::Column::CaseId.eq(id))
        .order_by_asc(task::Column::CreatedAt)
        .all(db);
    let messages = message::Entity::find()
        .filter(message::Column::CaseId.eq(id))
        .order_by_asc(message::Column::CreatedAt)
        .all(db);
    let case = case::Entity::find_by_id(id).one(db);
    let (case, notes, events, attachments, tasks, messages) =
        tokio::try_join!(case, notes, events, attachments, tasks, messages)?;
    let case = case.ok_or_else(not_found)?;

    // The case and the exchange with who reported it are bound to the server,
    // the rest to the case.
    let (of_server, of_case) = (case.guild_id.as_str(), context(id));
    let item = CaseInFull {
        case: ShownCase::of(&case, of_server),
        events: events.iter().map(ShownEvent::from).collect(),
        notes: notes
            .iter()
            .map(|note| ShownNote::of(note, &of_case))
            .collect(),
        attachments: attachments
            .iter()
            .map(|document| ShownDocument::of(document, &of_case))
            .collect(),
        tasks: tasks
            .iter()
            .map(|task| ShownTask::of(task, &of_case))
            .collect(),
        reporter_messages: messages
            .iter()
            .map(|message| ShownMessage::of(message, of_server))
            .collect(),
    };
    Ok((status, Json(CaseAnswer { item, added })).into_response())
}

#[derive(Serialize)]
struct CaseAnswer<'a> {
    item: CaseInFull<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    added: Option<usize>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CaseInFull<'a> {
    #[serde(flatten)]
    case: ShownCase<'a>,
    events: Vec<ShownEvent<'a>>,
    notes: Vec<ShownNote<'a>>,
    attachments: Vec<ShownDocument<'a>>,
    tasks: Vec<ShownTask<'a>>,
    reporter_messages: Vec<ShownMessage<'a>>,
}
