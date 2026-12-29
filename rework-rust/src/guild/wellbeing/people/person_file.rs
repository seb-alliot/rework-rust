//! `GET /wellbeing/profiles/{subject_user_id}`: what the cell keeps on a person, its notes
//! opened. Each reading leaves a line in the journal, never what it says.
use std::sync::LazyLock;

use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::profile_changes::{PersonInPath, ShownPersonNote, enter};
use crate::{cases::openings, check_session, listed, readable_text};
use base_web::{limits::rate_limiter, response::Failure};
use base_writing::format::IsoDate;
use entities_support::{wellbeing_profile as profile, wellbeing_profile_note as note};
use guild_core::access::InGuild;

/// Who opens a file again within a quarter of an hour isn't written twice.
static READINGS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(1, 15 * 60));

#[derive(Serialize)]
struct FileAnswer<'a> {
    profile: ShownFile<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownFile<'a> {
    id: &'a str,
    guild_id: &'a str,
    subject_user_id: &'a str,
    subject_name: String,
    subject_left_at: Option<IsoDate>,
    tag_ids: &'a [String],
    created_at: IsoDate,
    updated_at: IsoDate,
    notes: Vec<ShownPersonNote<'a>>,
}

/// `null` for someone the cell keeps nothing on.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(PersonInPath { subject_user_id }): Path<PersonInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    check_session(&member)?;
    let cell = enter(db, member, &subject_user_id).await?;
    let person = search!(profile::Entity =>
        GuildId eq cell.guild_id(), SubjectUserId eq subject_user_id.as_str())
    .first(db)
    .await?;
    let Some(person) = person else {
        return Ok(Json(json!({ "profile": null })).into_response());
    };
    let notes = search!(note::Entity => ProfileId eq person.id.as_str(), asc CreatedAt)
        .all(db)
        .await?;

    let reading = format!("{}:{}:{}", cell.guild_id(), cell.user_id(), person.id);
    if READINGS.is_allowed(&reading) {
        let details = format!("Fiche {} ouverte.", person.id);
        let action = "Consultation fiche Cellule de suivi";
        cell.noted(&engine, "Sécurité", action, &details).await;
        openings::file_opened(&cell);
        openings::watch(&engine, &cell).await?;
    }
    let file = FileAnswer {
        profile: ShownFile {
            id: &person.id,
            guild_id: &person.guild_id,
            subject_user_id: &person.subject_user_id,
            subject_name: readable_text(&person.subject_name, &person.guild_id),
            subject_left_at: person.subject_left_at.map(IsoDate),
            tag_ids: listed(&person.tag_ids),
            created_at: IsoDate(person.created_at),
            updated_at: IsoDate(person.updated_at),
            notes: notes.iter().map(ShownPersonNote::of).collect(),
        },
    };
    Ok(Json(file).into_response())
}
