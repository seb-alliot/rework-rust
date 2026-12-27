//! Adding words, and merging those written twice.
use runique::prelude::Serialize;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use sea_orm::{ConnectionTrait, TransactionTrait};
use sea_query::CaseStatement;

use super::{TARGET, category_in, listed, normalised, refused};
use base_database::{db::now, whole_row::whole_row};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use bot_administrators::{Admin, Decision};
use entities_protection::banned_word::{ActiveModel, Column, Entity};
use forms_nicknames::is_reserved;
use unicode_normalization::UnicodeNormalization;

/// The words rewritten by one query: a query takes a limited number of values.
const WORDS_AT_ONCE: usize = 1000;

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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddedWordsAnswer {
    pub ok: bool,
    pub created_count: usize,
    pub updated_count: usize,
    pub words: Vec<Value>,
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
    let words: Vec<_> = words.iter().map(whole_row).collect();
    Ok(Json(AddedWordsAnswer {
        ok: true,
        created_count: added,
        updated_count: changed,
        words,
    })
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddedWordsCleanUpAnswer {
    pub ok: bool,
    pub cleaned_count: usize,
    pub duplicate_count: usize,
    pub words: Vec<ListedWord>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedWord {
    pub id: String,
    pub word: String,
    pub category: String,
    pub enabled: bool,
    pub guild_id: Option<String>,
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
    for rewritten in rewritten.chunks(WORDS_AT_ONCE) {
        let words = rewritten
            .iter()
            .fold(CaseStatement::new(), |words, (id, word)| {
                words.case(Column::Id.eq(id.as_str()), Expr::value(word.as_str()))
            });
        Entity::update_many()
            .col_expr(Column::Word, words.into())
            .filter(Column::Id.is_in(rewritten.iter().map(|(id, _)| id.as_str())))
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
    let words: Vec<_> = listed(db)
        .await?
        .into_iter()
        .map(|word| ListedWord {
            id: word.id,
            word: word.word,
            category: word.category,
            enabled: word.enabled,
            guild_id: word.guild_id,
        })
        .collect();
    Ok(Json(AddedWordsCleanUpAnswer {
        ok: true,
        cleaned_count: cleaned,
        duplicate_count: removed,
        words,
    })
    .into_response())
}
