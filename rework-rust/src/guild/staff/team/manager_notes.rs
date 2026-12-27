//! `/staff/{staff_user_id}/notes`: what the managers wrote about a member
//! of the staff. Only administrators read them, as only they write them.
//!
//! Writing a note stays with the bot: a report is copied to the staff's own
//! server.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use crate::{account_in, enter, line_named, record_write, refused, section_closed};
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_team::staff_manager_note as note;
use guild_core::{
    access::InGuild,
    network::data_server,
    staff_rows::{StaffMember, staff_by_id},
};

#[derive(Deserialize)]
pub struct NotesInPath {
    staff_user_id: String,
}

/// `GET /staff/{staff_user_id}/notes`, the latest first, each with the line
/// of who wrote it. `staff_user_id` is a Discord account: the bot only
/// answers this path for digits.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(NotesInPath { staff_user_id }): Path<NotesInPath>,
) -> Result<Response, Failure> {
    account_in(&staff_user_id)?;
    let db = &engine.db;
    enter(db, &member).await?;
    if !member.access.can_manage_settings() {
        return Err(section_closed());
    }

    let data_id = data_server(db, &member.guild_id).await;
    // The notes are kept under the member's line in the staff. The bot looked
    // for them under the Discord account itself, and never found any.
    let notes = match line_named(db, &data_id, &staff_user_id).await? {
        Some(line) => {
            note::Entity::find()
                .filter(note::Column::GuildId.eq(data_id.as_str()))
                .filter(note::Column::StaffUserId.eq(line))
                .order_by_desc(note::Column::CreatedAt)
                .all(db)
                .await?
        }
        None => Vec::new(),
    };
    let authors: HashSet<&str> = notes
        .iter()
        .map(|note| note.author_user_id.as_str())
        .collect();
    let authors = staff_by_id(db, authors.into_iter()).await?;

    let notes = notes
        .iter()
        .map(|note| SignedNote {
            note: note.into(),
            author: authors.get(&note.author_user_id).map(StaffMember::from),
        })
        .collect();
    Ok(Json(NotesAnswer { notes }).into_response())
}

#[derive(Serialize)]
struct NotesAnswer<'a> {
    notes: Vec<SignedNote<'a>>,
}

#[derive(Serialize)]
struct SignedNote<'a> {
    #[serde(flatten)]
    note: ManagerNote<'a>,
    author: Option<StaffMember<'a>>,
}

/// A note under the names the database gives its columns.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagerNote<'a> {
    id: &'a str,
    guild_id: &'a str,
    staff_user_id: &'a str,
    author_user_id: &'a str,
    content: &'a str,
    title: Option<&'a str>,
    category: &'a str,
    warning_id: Option<&'a str>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a note::Model> for ManagerNote<'a> {
    fn from(note: &'a note::Model) -> Self {
        Self {
            id: &note.id,
            guild_id: &note.guild_id,
            staff_user_id: &note.staff_user_id,
            author_user_id: &note.author_user_id,
            content: &note.content,
            title: note.title.as_deref(),
            category: &note.category,
            warning_id: note.warning_id.as_deref(),
            created_at: IsoDate(note.created_at),
            updated_at: IsoDate(note.updated_at),
        }
    }
}

#[derive(Deserialize)]
pub struct NoteInPath {
    staff_user_id: String,
    note_id: String,
}

/// `DELETE /staff/{staff_user_id}/notes/{note_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(NoteInPath {
        staff_user_id,
        note_id,
    }): Path<NoteInPath>,
) -> Result<Response, Failure> {
    account_in(&staff_user_id)?;
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let removed = note::Entity::delete_many()
        .filter(note::Column::Id.eq(note_id.as_str()))
        .filter(note::Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(refused(StatusCode::NOT_FOUND, "api.annotation_not_found"));
    }

    let details = format!("Note supprimée: {note_id}");
    record_write(&engine, &member, "Suppression note manager", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
