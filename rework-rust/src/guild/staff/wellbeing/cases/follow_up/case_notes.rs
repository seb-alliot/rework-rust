//! `/wellbeing/cases/{case_id}/notes`: what the cell writes on a case, and the notes their
//! author corrects.
use runique::{
    chrono::TimeDelta,
    prelude::{serde_json::Value, *},
    sea_orm::{DatabaseTransaction, TransactionTrait},
};

use crate::{
    Cell, alerts,
    cases::{
        CaseInPath,
        case_record::{add_events, context, locked, mark_case_active},
        reading::{shown_case::ShownNote, whole_case::case_answer},
    },
    people::team,
    sealed,
};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::{is_discord_id, strings_in},
    sent_values::{cut_text, text},
};
use entities_support::wellbeing_case_note::{ActiveModel, Entity, Model};
use guild_core::access::Own;

const LONGEST: usize = 4000;
/// How many colleagues a note may call.
const MOST_CALLED: usize = 5;
/// How long its author may correct a note.
const CORRECTION_HOURS: i64 = 48;

#[derive(Deserialize)]
pub struct NoteInPath {
    case_id: String,
    note_id: String,
}

/// What is kept of the note sent.
pub(in crate::cases) fn content_in(sent: &Value) -> Result<&str, Failure> {
    let content = cut_text(text(sent.get("content")), LONGEST);
    if content.is_empty() {
        let why = "api.wellbeing_note_required";
        return Err(Failure::wrong(why));
    }
    Ok(content)
}

/// Adds a note of the member to a case already locked. `seen_as` says where they write
/// from, when they aren't in its cell.
pub(in crate::cases) async fn write_note(
    transaction: &DatabaseTransaction,
    cell: &Cell,
    case_id: &str,
    content: &str,
    seen_as: Option<&str>,
) -> Result<Model, Failure> {
    let note = ActiveModel {
        case_id: Set(case_id.to_owned()),
        author_id: Set(cell.user_id().to_owned()),
        author_name: Set(cell.user_name().to_owned()),
        content: Set(sealed(content, &context(case_id))?),
        ..Default::default()
    };
    let note = note.insert(transaction).await?;
    mark_case_active(transaction, case_id).await?;
    add_events(transaction, cell, case_id, &[("NOTE", seen_as)]).await?;
    Ok(note)
}

#[derive(Serialize)]
struct NoteAnswer<'a> {
    note: ShownNote<'a>,
}

pub(in crate::cases) fn note_answer(note: &Model) -> Response {
    let note = ShownNote::of(note, &context(&note.case_id));
    (StatusCode::CREATED, Json(NoteAnswer { note })).into_response()
}

/// `POST /wellbeing/cases/{case_id}/notes`: `{ content, notifyUserIds? }`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;

    let transaction = db.begin().await?;
    let case = locked(&transaction, &cell, &case_id).await?;
    let content = content_in(&sent)?;
    let note = write_note(&transaction, &cell, &case_id, content, None).await?;
    transaction.commit().await?;

    cell.tell_case_change(db, "annoté", Vec::new());
    let called = called_in(sent.get("notifyUserIds"));
    if !called.is_empty() {
        // Colleagues alone: neither the author nor the person it is about.
        let team = team::ids(&cell).await;
        let subject = case.subject_user_id.as_deref();
        let called = called
            .into_iter()
            .filter(|id| *id != cell.user_id() && Some(*id) != subject && team.contains(*id))
            .map(str::to_owned)
            .collect();
        let text = alerts::text_of("alert_mention", &[("actorId", cell.user_id())]);
        alerts::send_to(db, cell.guild_id(), called, text);
    }
    Ok(note_answer(&note))
}

/// The first members named in the list, each one once.
fn called_in(sent: Option<&Value>) -> Vec<&str> {
    let mut called: Vec<&str> = Vec::new();
    for id in strings_in(sent.unwrap_or(&Value::Null)) {
        if called.len() < MOST_CALLED && is_discord_id(id) && !called.contains(&id) {
            called.push(id);
        }
    }
    called
}

/// `PATCH /wellbeing/cases/{case_id}/notes/{note_id}`: `{ content }`. What was first
/// written stays readable.
pub async fn correct(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(NoteInPath { case_id, note_id }): Path<NoteInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;
    let no_note = || Failure::unknown("api.wellbeing_note_not_found");

    let transaction = db.begin().await?;
    // A case they may not know of has no note either.
    let known = locked(&transaction, &cell, &case_id).await;
    known.map_err(|failure| match failure {
        Failure::Refused(..) => no_note(),
        failure => failure,
    })?;
    let note = search!(Entity => Id eq note_id.as_str(), CaseId eq case_id.as_str())
        .into_select()
        .one(&transaction)
        .await?
        .ok_or_else(no_note)?;
    let is_recent = now() - note.created_at < TimeDelta::hours(CORRECTION_HOURS);
    if note.author_id != cell.user_id() || !is_recent {
        let why = "api.wellbeing_note_too_old";
        return Err(Failure::because(StatusCode::FORBIDDEN, why));
    }
    let mut corrected = ActiveModel {
        id: Set(note.id),
        content: Set(sealed(content_in(&sent)?, &context(&case_id))?),
        edited_at: Set(Some(now())),
        ..Default::default()
    };
    // The first text is kept once and for all, however many times it is corrected.
    if note.original_content.is_none_or(|text| text.is_empty()) {
        corrected.original_content = Set(Some(note.content));
    }
    corrected.update(&transaction).await?;
    add_events(&transaction, &cell, &case_id, &[("NOTE_EDITED", None)]).await?;
    transaction.commit().await?;

    cell.tell_case_change(db, "annoté (note corrigée)", Vec::new());
    case_answer(db, &case_id, StatusCode::OK, None).await
}
