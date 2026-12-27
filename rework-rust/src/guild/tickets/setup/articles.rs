//! `/tickets/articles`: the knowledge base of the support. The staff posts an article with
//! `/kb`, and the bot offers them to who is about to open a ticket.
use runique::{
    http::request::Request as Page,
    prelude::{
        Serialize,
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
    format::{IsoDate, strings_in},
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

/// An article as the dashboard reads it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownArticle<'a> {
    id: &'a str,
    guild_id: &'a str,
    title: &'a str,
    category: Option<&'a str>,
    content: &'a str,
    keywords: &'a [String],
    ticket_type_ids: &'a [String],
    enabled: bool,
    position: i32,
    suggested_count: i32,
    resolved_count: i32,
    posted_count: i32,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a Model> for ShownArticle<'a> {
    fn from(saved: &'a Model) -> Self {
        Self {
            id: &saved.id,
            guild_id: &saved.guild_id,
            title: &saved.title,
            category: saved.category.as_deref(),
            content: &saved.content,
            keywords: &saved.keywords,
            ticket_type_ids: &saved.ticket_type_ids,
            enabled: saved.enabled,
            position: saved.position,
            suggested_count: saved.suggested_count,
            resolved_count: saved.resolved_count,
            posted_count: saved.posted_count,
            created_at: IsoDate(saved.created_at),
            updated_at: IsoDate(saved.updated_at),
        }
    }
}

#[derive(Serialize)]
struct ArticlesAnswer<'a> {
    articles: Vec<ShownArticle<'a>>,
}

#[derive(Serialize)]
struct ArticleAnswer<'a> {
    article: ShownArticle<'a>,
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
    let articles = articles.iter().map(ShownArticle::from).collect();
    Ok(Json(ArticlesAnswer { articles }).into_response())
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
    let answer = Json(ArticleAnswer {
        article: (&saved).into(),
    });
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
    Ok(Json(ArticleAnswer {
        article: (&changed).into(),
    })
    .into_response())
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
