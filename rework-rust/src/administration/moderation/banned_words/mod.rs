//! `/api/admin/banned-words`: Kotbo's own list of refused words, which every
//! server gets.
mod added_words;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};
use sea_orm::ActiveValue;

use base_database::whole_row::whole_row;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::cut_text;
use bot_administrators::{Admin, Decision};
use entities_protection::banned_word::{ActiveModel, Column, Entity, Model};
use forms_nicknames::{CATEGORIES, LONGEST_WORD, is_reserved};

pub use added_words::{clean_up, save};

const TARGET: &str = "banned_word";

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// A word as it is compared: without the spaces around it, nor capitals.
fn normalised(word: &str) -> String {
    let lowered = word.trim().to_lowercase();
    cut_text(&lowered, LONGEST_WORD).to_string()
}

fn category_in(sent: Option<&Value>) -> &str {
    sent.and_then(Value::as_str)
        .filter(|category| CATEGORIES.contains(category))
        .unwrap_or(CATEGORIES[0])
}

/// The whole list, by word.
async fn listed(db: &ADb) -> Result<Vec<Model>, DbErr> {
    Entity::find()
        .filter(Column::GuildId.is_null())
        .order_by_asc(Column::Word)
        .all(db)
        .await
}

/// `GET /api/admin/banned-words`
pub async fn read(Extension(engine): Extension<AEngine>, _: Admin) -> Result<Response, Failure> {
    let words = listed(&engine.db).await?;
    let words: Vec<Value> = words.iter().map(whole_row).collect();
    Ok(Json(json!({ "words": words })).into_response())
}

#[derive(Deserialize)]
pub struct WordInPath {
    word_id: String,
}

async fn find_word(db: &ADb, id: &str) -> Result<Model, Failure> {
    Entity::find()
        .filter(Column::Id.eq(id))
        .filter(Column::GuildId.is_null())
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.global_word_not_found"))
}

/// `PATCH /api/admin/banned-words/{word_id}`: `{ word?, category?, enabled? }`
pub async fn edit(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(WordInPath { word_id }): Path<WordInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sent_word = body.get("word").and_then(Value::as_str);
    let sent_category = body.get("category").filter(|sent| sent.is_string());
    let sent_switch = body.get("enabled").and_then(Value::as_bool);
    if sent_word.is_none() && sent_category.is_none() && sent_switch.is_none() {
        return Err(refused(StatusCode::BAD_REQUEST, "api.global_word_nothing"));
    }
    let before = find_word(db, &word_id).await?;

    let word = sent_word.map_or_else(|| before.word.clone(), normalised);
    if word.is_empty() {
        return Err(refused(StatusCode::BAD_REQUEST, "api.global_word_empty"));
    }
    if is_reserved(&word.trim().to_lowercase()) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.banned_word_reserved"));
    }
    let taken = Entity::find()
        .filter(Column::GuildId.is_null())
        .filter(Column::Word.eq(word.as_str()))
        .filter(Column::Id.ne(word_id.as_str()))
        .count(db)
        .await?;
    if taken > 0 {
        return Err(refused(StatusCode::CONFLICT, "api.global_word_exists"));
    }

    let after = ActiveModel {
        id: ActiveValue::Unchanged(before.id.clone()),
        word: Set(word),
        category: Set(match sent_category {
            Some(sent) => category_in(Some(sent)).to_string(),
            None => before.category.clone(),
        }),
        enabled: Set(sent_switch.unwrap_or(before.enabled)),
        ..Default::default()
    }
    .update(db)
    .await?;

    let mut summary = format!("Mot interdit global modifié : « {} »", before.word);
    if before.word != after.word {
        summary += &format!(" devient « {} »", after.word);
    }
    let decision = Decision {
        action: "banned_word.update",
        target_type: Some(TARGET),
        target_id: Some(&word_id),
        summary,
        metadata: Some(json!({
            "word": after.word,
            "category": after.category,
            "enabled": after.enabled,
        })),
    };
    admin.log(db, decision).await;
    Ok(Json(json!({ "ok": true, "word": whole_row(&after) })).into_response())
}

/// `DELETE /api/admin/banned-words/{word_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(WordInPath { word_id }): Path<WordInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let removed = find_word(db, &word_id).await?;
    Entity::delete_by_id(removed.id).exec(db).await?;

    let decision = Decision {
        action: "banned_word.delete",
        target_type: Some(TARGET),
        target_id: Some(&word_id),
        summary: format!("Mot interdit global supprimé : « {} »", removed.word),
        metadata: None,
    };
    admin.log(db, decision).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
