//! `/regulation/articles`: adding an article of the rules, changing it, moving
//! it and removing it. Nothing moves on Discord at that moment: the message of
//! the rules only follows when the staff publishes them again.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::{DatabaseTransaction, TransactionTrait};

use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::{now, set_if_present},
        format::strings_in,
        request::JsonBody,
        response::Failure,
        sent_values::{number, text, whole_in},
    },
    entities::{
        guild,
        guild_regulation_article::{ActiveModel, Column, Entity, Model},
    },
    guild::{
        access::{InGuild, Own},
        features::{
            rights::Rights,
            sections::{self, Sections},
        },
        journal,
        network::data_server,
    },
};

/// The module, and its section.
const REGULATION: &str = "regulation";

#[derive(Deserialize)]
pub struct ArticleInPath {
    article_id: String,
}

fn wrong(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(key))
}

fn gone() -> Failure {
    let why = t("api.regulation_article_not_found");
    Failure::refused(StatusCode::NOT_FOUND, &why)
}

/// Refuses a server where the module is off, and who may neither manage the
/// server nor do what `may` asks of the section. Gives the server whose data
/// this one uses.
async fn enter(db: &ADb, member: &InGuild, may: fn(Rights) -> bool) -> Result<String, Failure> {
    let sections = Sections::of(db, member, REGULATION).await?;
    if !member.access.can_manage_settings() && !may(sections.rights(REGULATION)) {
        return Err(sections::admins_only());
    }
    Ok(data_server(db, &member.guild_id).await)
}

/// What follows a write: the journal, and what is kept of the server. The bot
/// doesn't tell the open pages of it.
async fn written(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Règlement",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(&engine.db, member, entry).await;
    forget_server_at_once(engine, &member.guild_id).await;
}

/// The rank sent for an article; `None` for what isn't a number.
fn sent_rank(body: &Value) -> Result<Option<i32>, Failure> {
    let Some(rank) = number(body.get("sortOrder")) else {
        return Ok(None);
    };
    whole_in(&Value::from(rank), &(i32::MIN..=i32::MAX))
        .map(Some)
        .ok_or_else(|| wrong("api.payload_invalid"))
}

/// Holds the server until the transaction ends: two changes at once would give
/// the same rank twice.
async fn hold_order(transaction: &DatabaseTransaction, data_id: &str) -> Result<(), DbErr> {
    guild::Entity::find_by_id(data_id)
        .select_only()
        .column(guild::Column::Id)
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple::<String>()
        .one(transaction)
        .await?;
    Ok(())
}

/// Numbers the articles from 0: those of `first` in that order, then the others
/// in the order they had. Unknown identifiers and repeated ones are left out.
/// Gives how many articles there are.
async fn renumber(
    transaction: &DatabaseTransaction,
    data_id: &str,
    first: &[&str],
) -> Result<usize, DbErr> {
    let mut others: Vec<String> = Entity::find()
        .select_only()
        .column(Column::Id)
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::CreatedAt)
        .into_tuple()
        .all(transaction)
        .await?;
    let mut ordered = Vec::with_capacity(others.len());
    for id in first {
        if let Some(at) = others.iter().position(|other| other == id) {
            ordered.push(others.remove(at));
        }
    }
    ordered.extend(others);

    let at = now();
    for (rank, id) in ordered.iter().enumerate() {
        Entity::update_many()
            .col_expr(Column::SortOrder, Expr::value(rank as i32))
            .col_expr(Column::UpdatedAt, Expr::value(at))
            .filter(Column::Id.eq(id.as_str()))
            .exec(transaction)
            .await?;
    }
    Ok(ordered.len())
}

/// The article as the page sends it, but its server and its rank.
fn new_article(body: &Value) -> Result<ActiveModel, Failure> {
    let title = text(body.get("title"));
    let description = text(body.get("description"));
    if title.is_empty() || description.is_empty() {
        return Err(wrong("api.regulation_article_incomplete"));
    }
    let emoji = match body.get("emoji") {
        None | Some(Value::Null) => None,
        Some(Value::String(emoji)) => Some(emoji.trim()).filter(|emoji| !emoji.is_empty()),
        Some(_) => return Err(wrong("api.payload_invalid")),
    };
    let enabled = match body.get("enabled") {
        None | Some(Value::Null) => true,
        Some(Value::Bool(enabled)) => *enabled,
        Some(_) => return Err(wrong("api.payload_invalid")),
    };
    Ok(ActiveModel {
        title: Set(title.to_string()),
        description: Set(description.to_string()),
        emoji: Set(emoji.map(str::to_string)),
        enabled: Set(enabled),
        ..Default::default()
    })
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
    hold_order(&transaction, &data_id).await?;
    let rank = match asked {
        Some(rank) => rank,
        None => Entity::find()
            .select_only()
            .column(Column::SortOrder)
            .filter(Column::GuildId.eq(data_id.as_str()))
            .order_by_desc(Column::SortOrder)
            .into_tuple::<i32>()
            .one(&transaction)
            .await?
            .map_or(0, |last| last.saturating_add(1)),
    };
    article.guild_id = Set(data_id.clone());
    article.sort_order = Set(rank);
    let article = article.insert(&transaction).await?;
    renumber(&transaction, &data_id, &[]).await?;
    transaction.commit().await?;

    let details = format!("Article \"{}\" ajouté au règlement.", article.title);
    written(&engine, &member, "Création article règlement", &details).await;
    let answer = json!({ "ok": true, "articleId": article.id });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// `PATCH /regulation/articles/reorder`: `{ articleIds }`, the articles to put
/// first, in their new order.
pub async fn reorder(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, |rights| rights.can_configure).await?;
    let first: Vec<&str> = body
        .get("articleIds")
        .into_iter()
        .flat_map(strings_in)
        .filter(|id| !id.is_empty())
        .collect();
    if first.is_empty() {
        return Err(wrong("api.regulation_order_invalid"));
    }

    let transaction = db.begin().await?;
    hold_order(&transaction, &data_id).await?;
    let count = renumber(&transaction, &data_id, &first).await?;
    transaction.commit().await?;

    let details = format!("{count} article(s) réorganisé(s).");
    let action = "Réordonnancement articles règlement";
    written(&engine, &member, action, &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

async fn article_of<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    article_id: &str,
) -> Result<Model, Failure> {
    Entity::find_by_id(article_id)
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?
        .ok_or_else(gone)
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
        return Err(wrong("api.regulation_article_incomplete"));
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
        DbErr::RecordNotUpdated => gone(),
        error => error.into(),
    })?;

    let details = format!("Article \"{}\" mis à jour.", article.title);
    written(&engine, &member, "Modification article règlement", &details).await;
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
    hold_order(&transaction, &data_id).await?;
    let article = article_of(&transaction, &data_id, &article_id).await?;
    let removed = Entity::delete_by_id(article_id.as_str())
        .exec(&transaction)
        .await?;
    if removed.rows_affected == 0 {
        return Err(gone());
    }
    renumber(&transaction, &data_id, &[]).await?;
    transaction.commit().await?;

    let details = format!("Article \"{}\" supprimé du règlement.", article.title);
    written(&engine, &member, "Suppression article règlement", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
