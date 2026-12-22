//! `/analytics/annotations`: dated notes put on the curves ("tournament",
//! "ad on X"). Whoever reads the statistics writes them.
//!
//! Listing them names their authors from Discord: the bot keeps it.
use chrono::NaiveDate;
use runique::{
    prelude::*,
    translation::{t, tf},
};
use serde_json::{Value, json};

use super::enter_to_write;
use crate::{
    common::{request::JsonBody, response::Failure, sent_values::length},
    entities::analytics_annotation::{ActiveModel, Column, Entity},
    guild::access::Own,
};

const LONGEST_LABEL: usize = 80;
const MOST_PER_SERVER: u64 = 1000;

#[derive(Deserialize)]
pub struct NoteInPath {
    id: String,
}

/// A day written `YYYY-MM-DD`, `None` for anything else.
fn day_in(sent: Option<&Value>) -> Option<&str> {
    let day = sent?.as_str()?;
    let has_the_form = day.len() == 10
        && day.bytes().enumerate().all(|(place, byte)| match place {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    (has_the_form && NaiveDate::parse_from_str(day, "%Y-%m-%d").is_ok()).then_some(day)
}

/// `POST /analytics/annotations`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_write(db, &member).await?;
    let Some(day) = day_in(body.get("dateKey")) else {
        let why = t("api.annotation_date_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    // Runs of spaces and line breaks count for one space.
    let label = body
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
    if label.is_empty() || length(&label) > LONGEST_LABEL {
        let why = tf("api.annotation_label_invalid", &[LONGEST_LABEL]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }

    let guild_id = member.guild_id.as_str();
    let kept = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .count(db)
        .await?;
    if kept >= MOST_PER_SERVER {
        let why = t("api.annotation_limit");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }
    let note = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        author_id: Set(member.session.user_id.clone()),
        date_key: Set(day.to_string()),
        label: Set(label),
        ..Default::default()
    }
    .insert(db)
    .await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": note.id }))).into_response())
}

/// `DELETE /analytics/annotations/{id}`: the author removes their note, an
/// administrator any of them.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(NoteInPath { id }): Path<NoteInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_write(db, &member).await?;
    let note = Entity::find_by_id(id.as_str())
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .one(db)
        .await?;
    let Some(note) = note else {
        let why = t("api.annotation_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    if note.author_id != member.session.user_id && !member.access.can_manage_settings() {
        let why = t("api.annotation_author_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    Entity::delete_by_id(note.id).exec(db).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
