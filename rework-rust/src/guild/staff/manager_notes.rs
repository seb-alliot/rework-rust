//! `GET /staff/{staff_user_id}/notes`: what the managers wrote about a member
//! of the staff. Only administrators read them, as only they write them.
//!
//! Writing and deleting a note stay with the bot: a report is copied to the
//! staff's own server.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::{enter, line_named, section_closed};
use crate::{
    common::{format::iso_date, response::Failure},
    entities::staff_manager_note as note,
    guild::{
        absences::{rows, staff_by_id},
        access::InGuild,
        network::data_server,
    },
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
    if staff_user_id.is_empty() || !staff_user_id.bytes().all(|byte| byte.is_ascii_digit()) {
        let why = t("api.route_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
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
    let authors: Vec<&str> = notes
        .iter()
        .map(|note| note.author_user_id.as_str())
        .collect();
    let authors = staff_by_id(db, authors.into_iter()).await?;

    let notes: Vec<Value> = notes
        .iter()
        .map(|note| {
            json!({
                "id": note.id,
                "guildId": note.guild_id,
                "staffUserId": note.staff_user_id,
                "authorUserId": note.author_user_id,
                "content": note.content,
                "title": note.title,
                "category": note.category,
                "warningId": note.warning_id,
                "createdAt": iso_date(&note.created_at),
                "updatedAt": iso_date(&note.updated_at),
                "author": authors.get(&note.author_user_id).map(rows::staff_member),
            })
        })
        .collect();
    Ok(Json(json!({ "notes": notes })).into_response())
}
