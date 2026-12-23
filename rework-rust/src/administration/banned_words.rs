//! `/api/admin/banned-words`: Kotbo's own list of refused words, which every
//! server gets.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::{ActiveValue, ConnectionTrait, TransactionTrait};
use unicode_normalization::UnicodeNormalization;

use super::{Admin, Decision};
use crate::{
    common::{
        db::now,
        request::JsonBody,
        response::Failure,
        sent_values::{cut, text},
        whole_row::whole_row,
    },
    entities::banned_word::{ActiveModel, Column, Entity, Model},
    guild::automod::banned_words::{CATEGORIES, LONGEST_WORD, is_reserved},
};

const TARGET: &str = "banned_word";

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// A word as it is compared: without the spaces around it, nor capitals.
fn normalised(word: &str) -> String {
    let lowered = word.trim().to_lowercase();
    cut(&lowered, LONGEST_WORD).to_string()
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

/// A word sent, with what is kept beside it.
struct Entry {
    word: String,
    category: String,
    is_enabled: bool,
}

/// The words that can be refused, each once: sent twice, the last one counts.
fn entries_in(body: &Value) -> Vec<Entry> {
    let sent = body.get("words").and_then(Value::as_array);
    let mut entries: Vec<Entry> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    for sent in sent.into_iter().flatten() {
        let word = normalised(text(sent.get("word")));
        if word.is_empty() || is_reserved(&word) {
            continue;
        }
        let entry = Entry {
            word: word.clone(),
            category: category_in(sent.get("category")).to_string(),
            is_enabled: sent.get("enabled").and_then(Value::as_bool).unwrap_or(true),
        };
        match places.get(&word) {
            Some(place) => entries[*place] = entry,
            None => {
                places.insert(word, entries.len());
                entries.push(entry);
            }
        }
    }
    entries
}

/// `POST /api/admin/banned-words`: `{ words: [{ word, category?, enabled? }] }`.
/// A word already there takes the new category and switch.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let is_empty = body
        .get("words")
        .and_then(Value::as_array)
        .is_none_or(Vec::is_empty);
    if is_empty {
        return Err(refused(StatusCode::BAD_REQUEST, "api.global_words_missing"));
    }
    let entries = entries_in(&body);
    if entries.is_empty() {
        return Err(refused(StatusCode::BAD_REQUEST, "api.global_words_invalid"));
    }

    let transaction = db.begin().await?;
    let mut known: HashMap<String, String> = HashMap::new();
    let already: Vec<(String, String)> = Entity::find()
        .select_only()
        .columns([Column::Word, Column::Id])
        .filter(Column::GuildId.is_null())
        .filter(Column::Word.is_in(entries.iter().map(|entry| entry.word.as_str())))
        .order_by_asc(Column::CreatedAt)
        .into_tuple()
        .all(&transaction)
        .await?;
    for (word, id) in already {
        known.entry(word).or_insert(id);
    }
    let (updated, created): (Vec<Entry>, Vec<Entry>) = entries
        .into_iter()
        .partition(|entry| known.contains_key(&entry.word));
    change(&transaction, &updated, &known).await?;
    if !created.is_empty() {
        let rows = created.iter().map(|entry| ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(None),
            word: Set(entry.word.clone()),
            category: Set(entry.category.clone()),
            enabled: Set(entry.is_enabled),
            created_at: Set(now()),
            updated_at: Set(now()),
        });
        Entity::insert_many(rows)
            .exec_without_returning(&transaction)
            .await?;
    }
    transaction.commit().await?;

    let (added, changed) = (created.len(), updated.len());
    let words: Vec<&str> = created
        .iter()
        .chain(&updated)
        .map(|entry| entry.word.as_str())
        .collect();
    let decision = Decision {
        action: "banned_word.upsert",
        target_type: Some(TARGET),
        summary: format!("Mots interdits globaux : {added} ajoutés, {changed} modifiés"),
        metadata: Some(json!({ "words": words })),
        ..Default::default()
    };
    admin.log(db, decision).await;
    let words = listed(db).await?;
    let words: Vec<Value> = words.iter().map(whole_row).collect();
    Ok(Json(json!({
        "ok": true,
        "createdCount": added,
        "updatedCount": changed,
        "words": words,
    }))
    .into_response())
}

/// Writes the words already there, one query for each category and switch.
async fn change<C: ConnectionTrait>(
    db: &C,
    entries: &[Entry],
    known: &HashMap<String, String>,
) -> Result<(), DbErr> {
    let mut alike: HashMap<(&str, bool), Vec<&str>> = HashMap::new();
    for entry in entries {
        if let Some(id) = known.get(&entry.word) {
            let place = (entry.category.as_str(), entry.is_enabled);
            alike.entry(place).or_default().push(id);
        }
    }
    for ((category, is_enabled), ids) in alike {
        Entity::update_many()
            .set(ActiveModel {
                category: Set(category.to_string()),
                enabled: Set(is_enabled),
                updated_at: Set(now()),
                ..Default::default()
            })
            .filter(Column::Id.is_in(ids))
            .exec(db)
            .await?;
    }
    Ok(())
}

/// `word` without its accents either: two words written the same but for that
/// are duplicates.
fn without_marks(word: &str) -> String {
    let plain: String = word
        .nfd()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `POST /api/admin/banned-words/cleanup`: removes the duplicates, of which
/// the oldest stays, and rewrites the words not in their usual form.
pub async fn clean_up(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let transaction = db.begin().await?;
    let words: Vec<(String, String)> = Entity::find()
        .select_only()
        .columns([Column::Id, Column::Word])
        .filter(Column::GuildId.is_null())
        .order_by_asc(Column::CreatedAt)
        .order_by_asc(Column::Id)
        .into_tuple()
        .all(&transaction)
        .await?;

    let mut seen: HashSet<String> = HashSet::new();
    let (mut kept, mut duplicates, mut rewritten) = (Vec::new(), Vec::new(), Vec::new());
    for (id, word) in words {
        let usual = normalised(&word);
        let key = without_marks(&usual);
        if key.is_empty() {
            continue;
        }
        if !seen.insert(key) {
            duplicates.push(id);
            continue;
        }
        if usual != word {
            rewritten.push((id.clone(), usual));
        }
        kept.push(id);
    }
    let (cleaned, removed) = (kept.len(), duplicates.len());

    if !duplicates.is_empty() {
        Entity::delete_many()
            .filter(Column::Id.is_in(duplicates))
            .exec(&transaction)
            .await?;
    }
    // The bot stamps every word it keeps; few of them change.
    if !kept.is_empty() {
        Entity::update_many()
            .set(ActiveModel {
                updated_at: Set(now()),
                ..Default::default()
            })
            .filter(Column::Id.is_in(kept))
            .exec(&transaction)
            .await?;
    }
    for (id, word) in rewritten {
        Entity::update_many()
            .set(ActiveModel {
                word: Set(word),
                ..Default::default()
            })
            .filter(Column::Id.eq(id))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;

    let decision = Decision {
        action: "banned_word.cleanup",
        target_type: Some(TARGET),
        summary: format!("Nettoyage des mots interdits globaux ({removed} doublons retirés)"),
        metadata: Some(json!({ "cleanedCount": cleaned, "duplicateCount": removed })),
        ..Default::default()
    };
    admin.log(db, decision).await;
    let words: Vec<Value> = listed(db)
        .await?
        .iter()
        .map(|word| {
            json!({
                "id": word.id,
                "word": word.word,
                "category": word.category,
                "enabled": word.enabled,
                "guildId": word.guild_id,
            })
        })
        .collect();
    Ok(Json(json!({
        "ok": true,
        "cleanedCount": cleaned,
        "duplicateCount": removed,
        "words": words,
    }))
    .into_response())
}

#[derive(Deserialize)]
pub struct WordInPath {
    word_id: String,
}

async fn found(db: &ADb, id: &str) -> Result<Model, Failure> {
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
    let before = found(db, &word_id).await?;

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
    let removed = found(db, &word_id).await?;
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
