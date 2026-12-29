//! `/regulation/articles`: adding an article of the rules, changing it, moving
//! it and removing it. Nothing moves on Discord at that moment: the message of
//! the rules only follows when the staff publishes them again.
mod article_order;

use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use article_order::{renumber, sent_rank};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::set_if_present;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_servers::guild_regulation_article::{ActiveModel, Column, Entity, Model};
use guild_core::{
    access::{InGuild, Own},
    features::{
        rights::Rights,
        sections::{self, Sections},
    },
    hold_server, journal,
    network::data_server,
};

pub use article_order::reorder;

/// The module, and its section.
const REGULATION: &str = "regulation";

#[derive(Deserialize)]
pub struct ArticleInPath {
    article_id: String,
}

fn bad_request(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(key))
}

fn article_not_found() -> Failure {
    let why = t("api.regulation_article_not_found");
    Failure::refused(StatusCode::NOT_FOUND, &why)
}

/// Refuses a server where the module is off, and who may neither manage the
/// server nor do what `may` asks of the section. Gives the server whose data
/// this one uses.
pub(super) async fn enter(
    db: &ADb,
    member: &InGuild,
    may: fn(Rights) -> bool,
) -> Result<String, Failure> {
    let sections = Sections::of(db, member, REGULATION).await?;
    if !member.access.can_manage_settings() && !may(sections.rights(REGULATION)) {
        return Err(sections::admins_only());
    }
    Ok(data_server(db, &member.guild_id).await)
}

/// What follows a write: the journal, and what is kept of the server. The bot
/// doesn't tell the open pages of it.
pub(super) async fn record_write(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
    note(&engine.db, member, action, details).await;
    forget_server_at_once(engine, &member.guild_id).await;
}

async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Règlement",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}

/// The article as the page sends it, but its server and its rank.
fn new_article(body: &Value) -> Result<ActiveModel, Failure> {
    let title = text(body.get("title"));
    let description = text(body.get("description"));
    if title.is_empty() || description.is_empty() {
        return Err(bad_request("api.regulation_article_incomplete"));
    }
    let emoji = match body.get("emoji") {
        None | Some(Value::Null) => None,
        Some(Value::String(emoji)) => Some(emoji.trim()).filter(|emoji| !emoji.is_empty()),
        Some(_) => return Err(bad_request("api.payload_invalid")),
    };
    let enabled = match body.get("enabled") {
        None | Some(Value::Null) => true,
        Some(Value::Bool(enabled)) => *enabled,
        Some(_) => return Err(bad_request("api.payload_invalid")),
    };
    Ok(ActiveModel {
        title: Set(title.to_string()),
        description: Set(description.to_string()),
        emoji: Set(emoji.map(str::to_string)),
        enabled: Set(enabled),
        ..Default::default()
    })
}

/// The rank after the last article of the server `data_id`.
async fn next_rank(transaction: &DatabaseTransaction, data_id: &str) -> Result<i32, DbErr> {
    let last = search!(Entity => GuildId eq data_id, desc SortOrder)
        .into_select()
        .select_only()
        .column(Column::SortOrder)
        .into_tuple::<i32>()
        .one(transaction)
        .await?;
    Ok(last.map_or(0, |last| last.saturating_add(1)))
}

async fn note_added(db: &ADb, member: &InGuild, title: &str) {
    let details = format!("Article \"{title}\" ajouté au règlement.");
    note(db, member, "Création article règlement", &details).await;
}

/// `POST /regulation/articles`: an article more, the last one unless the page
/// gives its rank.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, |rights| rights.can_configure).await?;
    let mut article = new_article(&body)?;
    let asked = sent_rank(&body)?;

    let transaction = db.begin().await?;
    hold_server(&transaction, &data_id).await?;
    let rank = match asked {
        Some(rank) => rank,
        None => next_rank(&transaction, &data_id).await?,
    };
    article.guild_id = Set(data_id.clone());
    article.sort_order = Set(rank);
    let article = article.insert(&transaction).await?;
    renumber(&transaction, &data_id, &[]).await?;
    transaction.commit().await?;

    note_added(db, &member, &article.title).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    let answer = json!({ "ok": true, "articleId": article.id });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// The articles `sent` more, after those of the server and in their order: all of them, or
/// none.
pub async fn add_all(engine: &AEngine, member: &InGuild, sent: &[Value]) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = enter(db, member, |rights| rights.can_configure).await?;
    let articles = sent
        .iter()
        .map(new_article)
        .collect::<Result<Vec<_>, _>>()?;
    if articles.is_empty() {
        return Ok(());
    }

    let transaction = db.begin().await?;
    hold_server(&transaction, &data_id).await?;
    let mut titles = Vec::with_capacity(articles.len());
    for (rank, mut article) in (next_rank(&transaction, &data_id).await?..).zip(articles) {
        article.guild_id = Set(data_id.clone());
        article.sort_order = Set(rank);
        titles.push(article.insert(&transaction).await?.title);
    }
    renumber(&transaction, &data_id, &[]).await?;
    transaction.commit().await?;

    for title in titles {
        note_added(db, member, &title).await;
    }
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}

async fn article_of<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    article_id: &str,
) -> Result<Model, Failure> {
    search!(Entity => Id eq article_id, GuildId eq data_id)
        .into_select()
        .one(db)
        .await?
        .ok_or_else(article_not_found)
}

/// `PATCH /regulation/articles/{article_id}`: what isn't sent, or not as it
/// should be, stays as it is.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ArticleInPath { article_id }): Path<ArticleInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, |rights| rights.can_configure).await?;
    let current = article_of(db, &data_id, &article_id).await?;
    let sent = |name: &str| {
        let text = body.get(name).and_then(Value::as_str);
        text.map(|text| text.trim().to_string())
    };
    let (title, description) = (sent("title"), sent("description"));
    let is_incomplete = title.as_ref().unwrap_or(&current.title).is_empty()
        || description
            .as_ref()
            .unwrap_or(&current.description)
            .is_empty();
    if is_incomplete {
        return Err(bad_request("api.regulation_article_incomplete"));
    }
    let emoji = sent("emoji").map(|emoji| Some(emoji).filter(|emoji| !emoji.is_empty()));

    let article = ActiveModel {
        id: Set(current.id),
        title: set_if_present(title),
        description: set_if_present(description),
        emoji: set_if_present(emoji),
        sort_order: set_if_present(sent_rank(&body)?),
        enabled: set_if_present(body.get("enabled").and_then(Value::as_bool)),
        ..Default::default()
    };
    let article = article.update(db).await.map_err(|error| match error {
        // Removed since it was read.
        DbErr::RecordNotUpdated => article_not_found(),
        error => error.into(),
    })?;

    let details = format!("Article \"{}\" mis à jour.", article.title);
    record_write(&engine, &member, "Modification article règlement", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `DELETE /regulation/articles/{article_id}`: the next ones move up.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ArticleInPath { article_id }): Path<ArticleInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, |rights| rights.can_delete).await?;

    let transaction = db.begin().await?;
    hold_server(&transaction, &data_id).await?;
    let article = article_of(&transaction, &data_id, &article_id).await?;
    let removed = Entity::delete_by_id(article_id.as_str())
        .exec(&transaction)
        .await?;
    if removed.rows_affected == 0 {
        return Err(article_not_found());
    }
    renumber(&transaction, &data_id, &[]).await?;
    transaction.commit().await?;

    let details = format!("Article \"{}\" supprimé du règlement.", article.title);
    record_write(&engine, &member, "Suppression article règlement", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
