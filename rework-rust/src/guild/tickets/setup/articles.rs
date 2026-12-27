//! `/tickets/articles`: the knowledge base of the support. The staff posts an article with
//! `/kb`, and the bot offers them to who is about to open a ticket.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};
use sea_orm::ActiveValue::Unchanged;

use crate::{enter, formulaires::ArticleDetails};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::{iso_date, strings_in},
    sent_values::{number, text},
};
use entities_support::ticket_kb_article::{ActiveModel, Column, Entity, Model};
use form_shared::{save_in_row, sent_columns::checked, why_refused};
use guild_core::access::InGuild;

#[derive(Deserialize)]
pub struct ArticleInPath {
    article_id: String,
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

fn not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.ticket_article_not_found")
}

/// The article `sent`, each field that isn't there being that of `saved`, or its usual one.
fn read_article(sent: &Value, saved: Option<&Model>) -> Result<ActiveModel, Failure> {
    let text_of = |name: &str, own: Option<&str>| match sent.get(name) {
        None => own.map(str::to_string),
        value => ArticleDetails::kept(name, text(value)),
    };
    let own = |read: fn(&Model) -> &str| saved.map(read);
    let title = text_of("title", own(|saved| &saved.title))
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, ArticleDetails::NEEDS_TITLE))?;
    let content = text_of("content", own(|saved| &saved.content))
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, ArticleDetails::NEEDS_CONTENT))?;
    let list = |name: &str| sent.get(name).filter(|list| list.is_array());
    let keywords = list("keywords").map(|list| ArticleDetails::keywords_among(strings_in(list)));
    let types = list("ticketTypeIds").map(|list| ArticleDetails::types_among(strings_in(list)));
    let is_on = sent.get("enabled").and_then(Value::as_bool);
    let position = sent.get("position").and_then(|place| number(Some(place)));
    let position = position.map(|place| place.floor().clamp(0.0, f64::from(i32::MAX)) as i32);
    Ok(ActiveModel {
        title: Set(title),
        category: Set(text_of(
            "category",
            saved.and_then(|saved| saved.category.as_deref()),
        )),
        content: Set(content),
        keywords: Set(keywords
            .or_else(|| saved.map(|saved| saved.keywords.clone()))
            .unwrap_or_default()),
        ticket_type_ids: Set(types
            .or_else(|| saved.map(|saved| saved.ticket_type_ids.clone()))
            .unwrap_or_default()),
        enabled: Set(is_on.unwrap_or_else(|| saved.is_none_or(|saved| saved.enabled))),
        position: Set(position.unwrap_or_else(|| saved.map_or(0, |saved| saved.position))),
        updated_at: Set(now()),
        ..Default::default()
    })
}

fn article_as_json(saved: &Model) -> Value {
    json!({
        "id": saved.id,
        "guildId": saved.guild_id,
        "title": saved.title,
        "category": saved.category,
        "content": saved.content,
        "keywords": saved.keywords,
        "ticketTypeIds": saved.ticket_type_ids,
        "enabled": saved.enabled,
        "position": saved.position,
        "suggestedCount": saved.suggested_count,
        "resolvedCount": saved.resolved_count,
        "postedCount": saved.posted_count,
        "createdAt": iso_date(&saved.created_at),
        "updatedAt": iso_date(&saved.updated_at),
    })
}

/// `GET /tickets/articles`, in the order the server gave them, then by title.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let articles = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::Position)
        .order_by_asc(Column::Title)
        .all(db)
        .await?;
    let articles: Vec<Value> = articles.iter().map(article_as_json).collect();
    Ok(Json(json!({ "articles": articles })).into_response())
}

/// Saves the article `sent` from the page: the article `article_id`, or a new one
/// without it.
pub async fn save_sent(
    engine: &AEngine,
    member: &InGuild,
    article_id: Option<&str>,
    mut sent: ArticleDetails,
    request: &Page,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, member).await?;
    match article_id {
        Some(id) => save_in_row(sent.forms_mut(), ArticleDetails::NAME, "id", id),
        None => {
            // The address calls it `new`, which is no row.
            sent.forms_mut().set_path_params(&StrMap::new());
            // Not a field: the member can't send it.
            sent.add_value("guild_id", &data_id);
        }
    }
    let form = checked(sent, request).await?;
    if let Some(id) = article_id {
        let known = Entity::find_by_id(id)
            .filter(Column::GuildId.eq(data_id))
            .count(db)
            .await?;
        if known == 0 {
            return Err(not_found());
        }
    }
    if let Err(form) = Box::pin(form.save(db)).await {
        return Err(why_refused(form.forms()));
    }
    Ok(Json(json!({ "success": true })).into_response())
}

/// `POST /tickets/articles`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let mut new = read_article(&sent, None)?;
    new.guild_id = Set(data_id);
    let saved = new.insert(db).await?;
    let answer = Json(json!({ "article": article_as_json(&saved) }));
    Ok((StatusCode::CREATED, answer).into_response())
}

/// `PATCH /tickets/articles/{article_id}`: what isn't sent stays. The article of another
/// server isn't changed by guessing its id.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(ArticleInPath { article_id }): Path<ArticleInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let saved = Entity::find_by_id(article_id)
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    let mut changes = read_article(&sent, Some(&saved))?;
    changes.id = Unchanged(saved.id);
    let changed = changes.update(db).await?;
    Ok(Json(json!({ "article": article_as_json(&changed) })).into_response())
}

/// `DELETE /tickets/articles/{article_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(ArticleInPath { article_id }): Path<ArticleInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let deleted = Entity::delete_many()
        .filter(Column::Id.eq(article_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if deleted.rows_affected == 0 {
        return Err(not_found());
    }
    Ok(Json(json!({ "success": true })).into_response())
}
