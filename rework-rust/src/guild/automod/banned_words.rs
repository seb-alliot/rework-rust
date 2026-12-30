//! The words the moderation refuses, Kotbo's own list and the server's: shown
//! and written by `/dashboard/{guild_id}/security/filters/nicknames`.
//!
//! The bot keeps the lists in memory and copies them to Discord's AutoMod: it
//! is told after each write.
use runique::sea_orm::SqlErr;
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};

use base_bot::told::after_write::{self, tell_bot};
use base_database::db::{now, read_column};
use base_redis::{native_rules, shared_with_bot::forget_server_at_once};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{cut_text, text};
use entities_protection::banned_word::{self, Column, Entity};
use entities_servers::guild;
use forms_nicknames::{CATEGORIES, LONGEST_WORD, is_reserved};
use guild_core::{
    access::{Doing, InGuild, Own},
    features::sections::{self, Sections},
    journal,
    network::data_server,
};

/// The pages that read the list: nicknames, which also writes it, and AutoMod,
/// whose module holds it. One of them open is enough to read.
const NICKNAMES: &str = "nickname_moderation";
const AUTOMOD: &str = "automod";

const JOURNAL: &str = "Mots bannis";

#[derive(Serialize)]
pub struct GlobalAnswer {
    pub global: Vec<ListedWord>,
    pub custom: Vec<ListedWord>,
}

/// The two lists.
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
    Ok(Json(GlobalAnswer {
        global: of_kotbo,
        custom: of_server,
    })
    .into_response())
}

#[derive(Deserialize)]
pub struct WordInPath {
    word_id: String,
}

/// `POST /banned-words`
pub async fn send_word(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, &t(why));
    check_write(&engine.db, &member).await?;
    // Lower case may be longer: the cut comes after.
    let word = text(sent.get("word")).to_lowercase();
    let word = cut_text(&word, LONGEST_WORD);
    if word.is_empty() {
        return Err(refused("api.banned_word_missing"));
    }
    if is_reserved(word) {
        return Err(refused("api.banned_word_reserved"));
    }
    let asked = text(sent.get("category"));
    let category = CATEGORIES.into_iter().find(|known| *known == asked);
    let id = add(&engine, &member, word, category.unwrap_or(CATEGORIES[0])).await?;
    Ok((StatusCode::CREATED, Json(json!({ "ok": true, "id": id }))).into_response())
}

/// `PATCH /banned-words/{word_id}`
pub async fn send_switch(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(WordInPath { word_id }): Path<WordInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    check_write(&engine.db, &member).await?;
    let Some(is_enabled) = sent.get("enabled").and_then(Value::as_bool) else {
        let why = tf("api.field_not_switch", &["enabled"]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    switch(&engine, &member, &word_id, is_enabled).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `DELETE /banned-words/{word_id}`
pub async fn send_removal(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(WordInPath { word_id }): Path<WordInPath>,
) -> Result<Response, Failure> {
    remove(&engine, &member, &word_id).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Refuses a member who may not write the list.
pub async fn check_write(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, Doing::Writing).await
}

/// Adds `word`, in lower case, to the list of the server, and gives its identifier.
pub async fn add(
    engine: &AEngine,
    member: &InGuild,
    word: &str,
    category: &str,
) -> Result<String, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let already = search!(Entity => GuildId eq data_id.as_str(), Word eq word).count(db);
    let (allowed, already) = tokio::join!(allowed_in_nicknames(db, &member.guild_id), already);
    if allowed?.iter().any(|kept| kept == word) {
        let why = tf("api.banned_word_allowed", &[word]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    if already? > 0 {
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

    told(engine, &member.guild_id).await;
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Ajout mot banni",
        details: &format!("Mot \"{word}\" ajouté (catégorie: {category})"),
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
    Ok(added.id)
}

/// Turns the word `word_id` on or off.
pub async fn switch(
    engine: &AEngine,
    member: &InGuild,
    word_id: &str,
    is_enabled: bool,
) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let allowed = async {
        if is_enabled {
            allowed_in_nicknames(db, &member.guild_id).await
        } else {
            Ok(Vec::new())
        }
    };
    let (word, allowed) = tokio::try_join!(word_of_server(db, &data_id, word_id), allowed)?;
    let Some(word) = word else {
        let why = t("api.banned_word_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    if allowed.contains(&word.to_lowercase()) {
        let why = tf("api.banned_word_allowed_on", &[word.as_str()]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }

    Entity::update_many()
        .col_expr(Column::Enabled, Expr::value(is_enabled))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.eq(word_id))
        .exec(db)
        .await?;

    told(engine, &member.guild_id).await;
    Ok(())
}

/// Takes the word `word_id` out of the list of the server.
pub async fn remove(engine: &AEngine, member: &InGuild, word_id: &str) -> Result<(), Failure> {
    let db = &engine.db;
    enter(db, member, Doing::Removing).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let removed = Entity::delete_many()
        .filter(Column::Id.eq(word_id))
        .filter(Column::GuildId.eq(data_id))
        .exec_with_returning(db)
        .await?;
    let Some(banned_word::Model { word, .. }) = removed.into_iter().next() else {
        let why = t("api.banned_word_not_removable");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    told(engine, &member.guild_id).await;
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Suppression mot banni",
        details: &format!("Mot \"{word}\" supprimé"),
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
    Ok(())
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
    if are_copied(&engine.db, guild_id).await {
        native_rules::copy_nicknames(engine, guild_id);
    }
}

/// Whether Discord's AutoMod holds them too, as the server chose.
async fn are_copied(db: &ADb, guild_id: &str) -> bool {
    let column = guild::Column::NickModDiscordAutoModSync;
    let copied = read_column::<guild::Entity, _>(db, column, (guild::Column::Id, guild_id)).await;
    match copied {
        Ok(copied) => copied.unwrap_or(false),
        Err(error) => {
            tracing::warn!(%error, guild_id, "mots bannis non recopiés dans AutoMod");
            false
        }
    }
}

/// The words the server lets nicknames hold as they are.
async fn allowed_in_nicknames(db: &ADb, guild_id: &str) -> Result<Vec<String>, DbErr> {
    let allowed: Option<Option<Vec<String>>> = read_column::<guild::Entity, _>(
        db,
        guild::Column::NicknameModerationWhitelist,
        (guild::Column::Id, guild_id),
    )
    .await?;
    Ok(allowed.flatten().unwrap_or_default())
}

/// The word `word_id` of the server's own list; `None` for Kotbo's and for
/// another server's.
async fn word_of_server(db: &ADb, data_id: &str, word_id: &str) -> Result<Option<String>, DbErr> {
    search!(Entity => Id eq word_id, GuildId eq data_id)
        .into_select()
        .select_only()
        .column(Column::Word)
        .into_tuple()
        .one(db)
        .await
}

/// The server already bans that word.
fn already_there() -> Failure {
    Failure::refused(StatusCode::CONFLICT, &t("api.banned_word_exists"))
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

/// The words `listed` keeps, by category then in alphabetical order.
async fn words(db: &ADb, listed: sea_query::Expr) -> Result<Vec<ListedWord>, DbErr> {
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
        .map(|(id, word, category, enabled, guild_id)| ListedWord {
            id,
            word,
            category,
            enabled,
            guild_id,
        })
        .collect())
}
