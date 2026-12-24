//! `/api/dashboard/guilds/{guild_id}/banned-words`: the words the moderation
//! refuses, Kotbo's own list and the server's.
//!
//! The bot keeps the lists in memory and copies them to Discord's AutoMod: it
//! is told after each write.
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{Lang, t, tf},
    utils::aliases::ADb,
};
use sea_orm::SqlErr;

use crate::guild::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal, language,
    network::data_server,
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::{now, read_column},
        request::JsonBody,
        response::Failure,
        sent_values::{cut, text},
    },
    entities::{
        banned_word::{self, Column, Entity},
        guild,
    },
    routes::bot_rust::after_write::{self, tell_bot},
};

/// The pages that read the list: nicknames, which also writes it, and AutoMod,
/// whose module holds it. One of them open is enough to read.
const NICKNAMES: &str = "nickname_moderation";
const AUTOMOD: &str = "automod";

pub const CATEGORIES: [&str; 7] = [
    "custom",
    "racism",
    "threat",
    "sexual",
    "lgbtphobia",
    "hate",
    "insult",
];
pub const LONGEST_WORD: usize = 100;
/// What Discord allows in a nickname.
const LONGEST_NICKNAME: usize = 32;

const JOURNAL: &str = "Mots bannis";

/// The pieces of the nickname the moderation gives in place of a refused one,
/// in every language. A banned word holding one of them would get that
/// nickname refused in its turn.
static RESERVED: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut pieces: Vec<String> = Vec::new();
    for spoken in language::AVAILABLE {
        let nickname = Lang::from(spoken).get("bot.nickmod_safe_nickname");
        for piece in cut(nickname.trim(), LONGEST_NICKNAME).split('|') {
            let piece = piece.trim().to_lowercase();
            if !piece.is_empty() && !pieces.contains(&piece) {
                pieces.push(piece);
            }
        }
    }
    pieces
});

/// Whether refusing `word` would refuse the nickname given in place of one.
pub fn is_reserved(word: &str) -> bool {
    RESERVED.iter().any(|piece| word.contains(piece.as_str()))
}

enum Doing {
    Reading,
    Writing,
    Removing,
}

#[derive(Deserialize)]
pub struct WordInPath {
    word_id: String,
}

/// `GET /banned-words`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let (of_kotbo, of_server) = tokio::try_join!(
        words(db, Column::GuildId.is_null()),
        words(db, Column::GuildId.eq(data_id)),
    )?;
    Ok(Json(json!({ "global": of_kotbo, "custom": of_server })).into_response())
}

/// `POST /banned-words`: `{ word, category? }`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let lowered = text(body.get("word")).to_lowercase();
    let word = cut(&lowered, LONGEST_WORD);
    let sent = body.get("category").and_then(Value::as_str);
    let category = sent
        .filter(|category| CATEGORIES.contains(category))
        .unwrap_or(CATEGORIES[0]);

    if word.is_empty() {
        return Err(refused("api.banned_word_missing"));
    }
    if is_reserved(word) {
        return Err(refused("api.banned_word_reserved"));
    }
    if is_allowed_in_nicknames(db, &member.guild_id, word).await? {
        let why = tf("api.banned_word_allowed", &[word]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let already = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::Word.eq(word))
        .count(db)
        .await?;
    if already > 0 {
        return Err(already_there());
    }

    let added = banned_word::ActiveModel {
        guild_id: Set(Some(data_id)),
        word: Set(word.to_string()),
        category: Set(category.to_string()),
        ..Default::default()
    }
    .insert(db)
    .await
    // The same word sent twice at once: the second passes the count above,
    // and the database refuses it.
    .map_err(|error| match error.sql_err() {
        Some(SqlErr::UniqueConstraintViolation(_)) => already_there(),
        _ => error.into(),
    })?;

    told(&engine, &member.guild_id).await;
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Ajout mot banni",
        details: &format!("Mot \"{word}\" ajouté (catégorie: {category})"),
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    let answer = json!({ "ok": true, "id": added.id });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// `PATCH /banned-words/{word_id}`: `{ enabled }`
pub async fn switch(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(WordInPath { word_id }): Path<WordInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let Some(is_enabled) = body.get("enabled").and_then(Value::as_bool) else {
        return Err(refused("api.banned_word_switch_missing"));
    };
    let Some(word) = word_of_server(db, &data_id, &word_id).await? else {
        let why = t("api.banned_word_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    if is_enabled && is_allowed_in_nicknames(db, &member.guild_id, &word.to_lowercase()).await? {
        let why = tf("api.banned_word_allowed_on", &[word.as_str()]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }

    Entity::update_many()
        .col_expr(Column::Enabled, Expr::value(is_enabled))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.eq(word_id))
        .exec(db)
        .await?;

    told(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `DELETE /banned-words/{word_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(WordInPath { word_id }): Path<WordInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Removing).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let Some(word) = word_of_server(db, &data_id, &word_id).await? else {
        let why = t("api.banned_word_not_removable");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    Entity::delete_many()
        .filter(Column::Id.eq(word_id))
        .exec(db)
        .await?;

    told(&engine, &member.guild_id).await;
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Suppression mot banni",
        details: &format!("Mot \"{word}\" supprimé"),
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Refuses a server where neither module runs, and a member the sections
/// don't let do it. Only the nicknames page writes the list.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
    let sections = match Sections::of(db, member, AUTOMOD).await {
        Ok(sections) => sections,
        // The nicknames keep applying the list with AutoMod off.
        Err(automod_off) => Sections::of(db, member, NICKNAMES)
            .await
            .map_err(|_| automod_off)?,
    };
    if member.access.can_manage_settings() {
        return Ok(());
    }
    let nicknames = sections.rights(NICKNAMES);
    let (is_allowed, refusal) = match doing {
        Doing::Reading => (
            nicknames.can_view || sections.rights(AUTOMOD).can_view,
            sections::closed(NICKNAMES),
        ),
        Doing::Writing => (nicknames.can_configure, sections::admins_only()),
        Doing::Removing => (nicknames.can_delete, sections::admins_only()),
    };
    if is_allowed { Ok(()) } else { Err(refusal) }
}

/// The bot reads the server again, forgets the list it kept, copies it to
/// AutoMod and tells the pages open.
async fn told(engine: &AEngine, guild_id: &str) {
    forget_server_at_once(engine, guild_id).await;
    tell_bot(guild_id, after_write::BANNED_WORDS);
}

/// Whether the server lets nicknames hold `word` as it is.
async fn is_allowed_in_nicknames(db: &ADb, guild_id: &str, word: &str) -> Result<bool, DbErr> {
    let allowed: Option<Option<Vec<String>>> = read_column::<guild::Entity, _>(
        db,
        guild::Column::NicknameModerationWhitelist,
        (guild::Column::Id, guild_id),
    )
    .await?;
    let allowed = allowed.flatten().unwrap_or_default();
    Ok(allowed.iter().any(|kept| kept == word))
}

/// The word `word_id` of the server's own list; `None` for Kotbo's and for
/// another server's.
async fn word_of_server(db: &ADb, data_id: &str, word_id: &str) -> Result<Option<String>, DbErr> {
    Entity::find()
        .select_only()
        .column(Column::Word)
        .filter(Column::Id.eq(word_id))
        .filter(Column::GuildId.eq(data_id))
        .into_tuple()
        .one(db)
        .await
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

/// The server already bans that word.
fn already_there() -> Failure {
    Failure::refused(StatusCode::CONFLICT, &t("api.banned_word_exists"))
}

/// The words `listed` keeps, by category then in alphabetical order.
async fn words(db: &ADb, listed: sea_query::Expr) -> Result<Vec<Value>, DbErr> {
    let words: Vec<(String, String, String, bool, Option<String>)> = Entity::find()
        .select_only()
        .columns([
            Column::Id,
            Column::Word,
            Column::Category,
            Column::Enabled,
            Column::GuildId,
        ])
        .filter(listed)
        .order_by_asc(Column::Category)
        .order_by_asc(Column::Word)
        .into_tuple()
        .all(db)
        .await?;
    Ok(words
        .into_iter()
        .map(|(id, word, category, enabled, guild_id)| {
            json!({
                "id": id,
                "word": word,
                "category": category,
                "enabled": enabled,
                "guildId": guild_id,
            })
        })
        .collect())
}
