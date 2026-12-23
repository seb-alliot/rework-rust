//! `/wellbeing/profiles/{subject_user_id}/tags` and `/notes`: what the cell
//! writes on a person. Never on oneself, and each note has its last day.
use chrono::Months;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, TransactionTrait};

use super::{Cell, case_record::open_fields, customization::Customization, refused, sealed};
use crate::{
    common::{
        db::now,
        format::{is_discord_id, strings_in},
        request::JsonBody,
        response::Failure,
        sent_values::{cut, text},
        whole_row::whole_row,
    },
    entities::{wellbeing_profile as profile, wellbeing_profile_note as note},
    guild::access::{InGuild, Own},
};

const LONGEST_NOTE: usize = 4000;
const LONGEST_REASON: usize = 500;
/// How many months a note is kept, unless the owner chose otherwise.
const USUAL_MONTHS: i32 = 12;
/// The same for a note on health or private life, and for someone who left.
const SHORT_MONTHS: i32 = 3;

#[derive(Deserialize)]
pub struct PersonInPath {
    subject_user_id: String,
}

#[derive(Deserialize)]
pub struct NoteInPath {
    subject_user_id: String,
    note_id: String,
}

fn no_profile() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.wellbeing_profile_not_found")
}

/// The cell, for someone of the team writing about someone else.
async fn enter(db: &ADb, member: InGuild, subject_id: &str) -> Result<Cell, Failure> {
    let cell = Cell::enter_as_team(db, member).await?;
    if !is_discord_id(subject_id) {
        return Err(no_profile());
    }
    if subject_id == cell.user_id() {
        return Err(refused(StatusCode::FORBIDDEN, "api.wellbeing_profile_own"));
    }
    Ok(cell)
}

async fn profile_of<C: ConnectionTrait>(
    db: &C,
    cell: &Cell,
    subject_id: &str,
) -> Result<profile::Model, Failure> {
    profile::Entity::find()
        .filter(profile::Column::GuildId.eq(cell.guild_id()))
        .filter(profile::Column::SubjectUserId.eq(subject_id))
        .one(db)
        .await?
        .ok_or_else(no_profile)
}

fn context(profile_id: &str) -> String {
    format!("profile:{profile_id}")
}

/// When a note written or extended now is erased.
fn expiry(cell: &Cell, person: &profile::Model, sensitive: bool) -> NaiveDateTime {
    let chosen = cell.config.as_ref();
    let mut months = chosen.map_or(USUAL_MONTHS, |config| config.profile_retention_months);
    if sensitive || person.subject_left_at.is_some() {
        months = Ord::min(months, SHORT_MONTHS);
    }
    let now = now();
    // A month too short ends on its last day.
    now.checked_add_months(Months::new(months.unsigned_abs()))
        .unwrap_or(now)
}

fn shown(note: &note::Model) -> Value {
    let mut row = whole_row(note);
    let names = ["content", "extendedReason"];
    open_fields(&mut row, &names, &context(&note.profile_id));
    row
}

/// `PUT /wellbeing/profiles/{subject_user_id}/tags`: `{ tagIds }`, those of the
/// cell alone.
pub async fn write_tags(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(PersonInPath { subject_user_id }): Path<PersonInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = enter(db, member, &subject_user_id).await?;
    let person = profile_of(db, &cell, &subject_user_id).await?;

    let known = Customization::of(cell.config.as_ref()).tags;
    let mut tags: Vec<String> = Vec::new();
    for id in strings_in(sent.get("tagIds").unwrap_or(&Value::Null)) {
        if known.iter().any(|tag| tag.id == id) && tags.iter().all(|tag| tag != id) {
            tags.push(id.to_owned());
        }
    }
    let tagged = profile::ActiveModel {
        id: Unchanged(person.id),
        tag_ids: Set(Some(tags.clone())),
        ..Default::default()
    };
    tagged.update(db).await?;
    Ok(Json(json!({ "tagIds": tags })).into_response())
}

/// `POST /wellbeing/profiles/{subject_user_id}/notes`: `{ content,
/// subjectName?, sensitive? }`. The first one opens the file, under that name.
pub async fn add_note(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(PersonInPath { subject_user_id }): Path<PersonInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = enter(db, member, &subject_user_id).await?;

    let sensitive = sent.get("sensitive") == Some(&Value::Bool(true));
    let content = cut(text(sent.get("content")), LONGEST_NOTE);
    if content.is_empty() {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.wellbeing_note_required",
        ));
    }
    let name = match cut(text(sent.get("subjectName")), 100) {
        "" => subject_user_id.as_str(),
        name => name,
    };

    let transaction = db.begin().await?;
    let first = profile::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(cell.guild_id().to_owned()),
        subject_user_id: Set(subject_user_id.clone()),
        subject_name: Set(sealed(name, cell.guild_id())?),
        tag_ids: Set(Some(Vec::new())),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    };
    let key = [profile::Column::GuildId, profile::Column::SubjectUserId];
    profile::Entity::insert_many([first])
        .on_conflict_do_nothing_on(key)
        .exec_without_returning(&transaction)
        .await?;
    let person = profile_of(&transaction, &cell, &subject_user_id).await?;
    let note = note::ActiveModel {
        content: Set(sealed(content, &context(&person.id))?),
        expires_at: Set(expiry(&cell, &person, sensitive)),
        profile_id: Set(person.id.clone()),
        author_id: Set(cell.user_id().to_owned()),
        author_name: Set(cell.user_name().to_owned()),
        sensitive: Set(sensitive),
        ..Default::default()
    };
    let note = note.insert(&transaction).await?;
    transaction.commit().await?;

    let kind = if sensitive { " sensible" } else { "" };
    let details = format!("Note{kind} ajoutée à la fiche {}.", person.id);
    let action = "Note de fiche Cellule de suivi";
    cell.noted(&engine, "Manuel", action, &details).await;
    let answer = Json(json!({ "note": shown(&note) }));
    Ok((StatusCode::CREATED, answer).into_response())
}

/// The note `id` of someone's file.
async fn note_of(db: &ADb, person: &profile::Model, id: &str) -> Result<note::Model, Failure> {
    note::Entity::find_by_id(id)
        .filter(note::Column::ProfileId.eq(person.id.as_str()))
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.wellbeing_note_not_found"))
}

/// `POST /wellbeing/profiles/{subject_user_id}/notes/{note_id}/extend`:
/// `{ reason }`. The journal says there is one, only the file says which.
pub async fn extend_note(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<NoteInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = enter(db, member, &path.subject_user_id).await?;
    let person = profile_of(db, &cell, &path.subject_user_id).await?;
    let note = note_of(db, &person, &path.note_id).await?;
    let reason = cut(text(sent.get("reason")), LONGEST_REASON);
    if reason.is_empty() {
        let why = "api.wellbeing_note_reason_required";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    }

    let extended = note::ActiveModel {
        expires_at: Set(expiry(&cell, &person, note.sensitive)),
        id: Unchanged(note.id),
        purge_warned_at: Set(None),
        extended_at: Set(Some(now())),
        extended_by_id: Set(Some(cell.user_id().to_owned())),
        extended_by_name: Set(Some(cell.user_name().to_owned())),
        extended_reason: Set(Some(sealed(reason, &context(&person.id))?)),
        ..Default::default()
    };
    let note = extended.update(db).await?;

    let details = format!(
        "Note {} de la fiche {} gardée jusqu'au {}, motif consigné.",
        note.id,
        person.id,
        note.expires_at.format("%Y-%m-%d")
    );
    let action = "Prolongation note de fiche Cellule de suivi";
    cell.noted(&engine, "Sécurité", action, &details).await;
    Ok(Json(json!({ "note": shown(&note) })).into_response())
}

/// `DELETE /wellbeing/profiles/{subject_user_id}/notes/{note_id}`: by who wrote
/// it, and for good.
pub async fn remove_note(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<NoteInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = enter(db, member, &path.subject_user_id).await?;
    let person = profile_of(db, &cell, &path.subject_user_id).await?;
    let note = note_of(db, &person, &path.note_id).await?;
    if note.author_id != cell.user_id() {
        return Err(refused(
            StatusCode::FORBIDDEN,
            "api.wellbeing_note_not_yours",
        ));
    }
    note::Entity::delete_by_id(note.id.as_str())
        .exec(db)
        .await?;

    let details = format!(
        "Note {} de la fiche {} effacée par son auteur.",
        note.id, person.id
    );
    let action = "Effacement note de fiche Cellule de suivi";
    cell.noted(&engine, "Sécurité", action, &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
