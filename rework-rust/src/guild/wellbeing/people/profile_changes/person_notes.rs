//! The notes on a person, and their last day.
use runique::chrono::Months;
use runique::sea_orm::{ActiveValue::Unchanged, DerivePartialModel, TransactionTrait};
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::{PersonFile, PersonInPath, context, enter, profile_of};
use crate::{
    Cell,
    cases::shown_case::opened,
    formulaires::{NoteExtension, ProfileNote},
    refused, sealed,
};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::IsoDate, sent_values::text};
use entities_support::{wellbeing_profile as profile, wellbeing_profile_note as note};
use form_shared::sent_columns::checked;
use guild_core::access::{InGuild, Own};

/// How many months a note is kept, unless the owner chose otherwise.
const USUAL_MONTHS: i32 = 12;

/// The same for a note on health or private life, and for someone who left.
pub const SHORT_MONTHS: i32 = 3;

#[derive(Deserialize)]
pub struct NoteInPath {
    subject_user_id: String,
    note_id: String,
}

/// When a note written or extended now is erased.
fn expiry(cell: &Cell, person: &PersonFile, sensitive: bool) -> NaiveDateTime {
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

#[derive(Serialize)]
struct NoteAnswer<'a> {
    note: ShownPersonNote<'a>,
}

fn note_answer(status: StatusCode, note: &note::Model) -> Response {
    let note = ShownPersonNote::of(note);
    (status, Json(NoteAnswer { note })).into_response()
}

/// A note on a person, its texts opened.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPersonNote<'a> {
    id: &'a str,
    profile_id: &'a str,
    author_id: &'a str,
    author_name: &'a str,
    content: String,
    expires_at: IsoDate,
    sensitive: bool,
    purge_warned_at: Option<IsoDate>,
    extended_at: Option<IsoDate>,
    extended_by_id: Option<&'a str>,
    extended_by_name: Option<&'a str>,
    extended_reason: Option<String>,
    created_at: IsoDate,
}

impl<'a> ShownPersonNote<'a> {
    pub fn of(note: &'a note::Model) -> Self {
        let context = &context(&note.profile_id);
        Self {
            id: &note.id,
            profile_id: &note.profile_id,
            author_id: &note.author_id,
            author_name: &note.author_name,
            content: opened(&note.content, context),
            expires_at: IsoDate(note.expires_at),
            sensitive: note.sensitive,
            purge_warned_at: note.purge_warned_at.map(IsoDate),
            extended_at: note.extended_at.map(IsoDate),
            extended_by_id: note.extended_by_id.as_deref(),
            extended_by_name: note.extended_by_name.as_deref(),
            extended_reason: note
                .extended_reason
                .as_deref()
                .map(|text| opened(text, context)),
            created_at: IsoDate(note.created_at),
        }
    }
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
    let content = ProfileNote::content_in(text(sent.get("content")));
    if content.is_empty() {
        return Err(refused(StatusCode::BAD_REQUEST, ProfileNote::NEEDS_CONTENT));
    }
    let written = Written {
        content,
        subject: ProfileNote::subject_in(text(sent.get("subjectName"))),
        sensitive,
    };
    keep_note(&engine, &cell, &subject_user_id, written).await
}

/// The same from the form of the page.
pub async fn add_note_sent(
    engine: &AEngine,
    member: &InGuild,
    subject_id: &str,
    sent: ProfileNote,
    request: &Page,
) -> Result<Response, Failure> {
    let cell = enter(&engine.db, member.clone(), subject_id).await?;
    let form = checked(sent, request).await?;
    let written = Written {
        content: form.content(),
        subject: form.subject(),
        sensitive: form.is_sensitive(),
    };
    keep_note(engine, &cell, subject_id, written).await
}

/// A note, whichever way it was sent.
struct Written<'a> {
    content: &'a str,
    /// The name of the person, empty when it isn't known.
    subject: &'a str,
    sensitive: bool,
}

async fn keep_note(
    engine: &AEngine,
    cell: &Cell,
    subject_id: &str,
    written: Written<'_>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let Written {
        content,
        subject,
        sensitive,
    } = written;
    let name = if subject.is_empty() {
        subject_id
    } else {
        subject
    };

    let transaction = db.begin().await?;
    let first = profile::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(cell.guild_id().to_owned()),
        subject_user_id: Set(subject_id.to_owned()),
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
    let person = profile_of(&transaction, cell, subject_id).await?;
    let note = note::ActiveModel {
        content: Set(sealed(content, &context(&person.id))?),
        expires_at: Set(expiry(cell, &person, sensitive)),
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
    cell.noted(engine, "Manuel", action, &details).await;
    Ok(note_answer(StatusCode::CREATED, &note))
}

/// What the changes of a note check of it, without its text.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "note::Entity")]
struct KeptNote {
    id: String,
    author_id: String,
    sensitive: bool,
}

/// The note `id` of someone's file.
async fn note_of(db: &ADb, person: &PersonFile, id: &str) -> Result<KeptNote, Failure> {
    search!(note::Entity => Id eq id, ProfileId eq person.id.as_str())
        .into_select()
        .into_partial_model::<KeptNote>()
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
    let reason = NoteExtension::reason_in(text(sent.get("reason")));
    if reason.is_empty() {
        let why = NoteExtension::NEEDS_REASON;
        return Err(refused(StatusCode::BAD_REQUEST, why));
    }
    keep_longer(&engine, &cell, &person, note, reason).await
}

/// The same from the form of the page.
pub async fn extend_note_sent(
    engine: &AEngine,
    member: &InGuild,
    (subject_id, note_id): (&str, &str),
    sent: NoteExtension,
    request: &Page,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = enter(db, member.clone(), subject_id).await?;
    let person = profile_of(db, &cell, subject_id).await?;
    let note = note_of(db, &person, note_id).await?;
    let form = checked(sent, request).await?;
    keep_longer(engine, &cell, &person, note, form.reason()).await
}

async fn keep_longer(
    engine: &AEngine,
    cell: &Cell,
    person: &PersonFile,
    note: KeptNote,
    reason: &str,
) -> Result<Response, Failure> {
    let extended = note::ActiveModel {
        expires_at: Set(expiry(cell, person, note.sensitive)),
        id: Unchanged(note.id),
        purge_warned_at: Set(None),
        extended_at: Set(Some(now())),
        extended_by_id: Set(Some(cell.user_id().to_owned())),
        extended_by_name: Set(Some(cell.user_name().to_owned())),
        extended_reason: Set(Some(sealed(reason, &context(&person.id))?)),
        ..Default::default()
    };
    let note = extended.update(&engine.db).await?;

    let details = format!(
        "Note {} de la fiche {} gardée jusqu'au {}, motif consigné.",
        note.id,
        person.id,
        note.expires_at.format("%Y-%m-%d")
    );
    let action = "Prolongation note de fiche Cellule de suivi";
    cell.noted(engine, "Sécurité", action, &details).await;
    Ok(note_answer(StatusCode::OK, &note))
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
