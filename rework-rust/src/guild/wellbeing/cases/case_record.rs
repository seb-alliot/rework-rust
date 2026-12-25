//! A case of the cell, as the writes about it find it, mark it and give it
//! back.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::DatabaseTransaction;

use crate::{Cell, readable_text, refused};
use base::common::{
    database::{db::now, whole_row::whole_row},
    security::crypto::sha256_hex,
    web::response::Failure,
    writing::format::iso_date,
};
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

/// The case `id`, when the member may know of it. Locked until the end of
/// `transaction`: two writes at once don't start from the same history.
pub async fn locked(
    transaction: &DatabaseTransaction,
    cell: &Cell,
    id: &str,
) -> Result<case::Model, Failure> {
    case::Entity::find_by_id(id)
        .filter(cell.visible_cases())
        .lock_exclusive()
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

/// The case with everything it holds, readable.
pub async fn complete_case(db: &ADb, id: &str) -> Result<Value, Failure> {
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
    let mut shown = whole_row(&case);
    open_fields(&mut shown, &["title", "subjectName", "summary"], of_server);
    if let Some(fields) = shown.as_object_mut() {
        // The digest of the code stays here: only whether there is one is said.
        fields.remove("trackingCodeHash");
    }
    let has_code = case.tracking_code_hash.is_some_and(|hash| !hash.is_empty());
    shown["hasTrackingCode"] = json!(has_code);
    shown["events"] = events.iter().map(whole_row).collect();
    shown["notes"] = rows(&notes, &["content", "originalContent"], &of_case);
    shown["attachments"] = rows(&attachments, &["label", "url"], &of_case);
    shown["tasks"] = rows(&tasks, &["label"], &of_case);
    shown["reporterMessages"] = rows(&messages, &["content"], of_server);
    Ok(shown)
}

fn rows<M: ModelTrait>(rows: &[M], sealed: &[&str], context: &str) -> Value {
    rows.iter()
        .map(|row| {
            let mut row = whole_row(row);
            open_fields(&mut row, sealed, context);
            row
        })
        .collect()
}

/// Opens the texts `names` of a row; an empty one stays as it is.
pub fn open_fields(row: &mut Value, names: &[&str], context: &str) {
    for name in names {
        let Some(sealed) = row[*name].as_str().filter(|text| !text.is_empty()) else {
            continue;
        };
        row[*name] = json!(readable_text(sealed, context));
    }
}
