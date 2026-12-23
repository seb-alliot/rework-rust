//! `/api/admin/feature-pages`: the pages of Kotbo's website, one for each
//! feature, in French and in English. The website reads the published ones
//! when it is built, at `/api/public/feature-pages`.
//!
//! A draft may be unfinished. A published page is complete in both languages:
//! half an empty page would serve worse than none.
mod import;
mod site_build;
mod text;

use runique::axum::http::header::CACHE_CONTROL;
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::SqlErr;

use self::text::{Content, texts};
use super::{Admin, Decision};
use crate::{
    common::{format::iso_date, request::JsonBody, response::Failure, sent_values},
    entities::feature_page::{ActiveModel, Column, Entity, Model},
    guild::modules,
};

const TARGET: &str = "feature_page";
const LONGEST_KEY: usize = 60;
const LONGEST_SLUG: usize = 80;
const MOST_MODULES: usize = 10;
const LONGEST_MODULE: usize = 60;

#[derive(Deserialize)]
pub struct PageInPath {
    page_id: String,
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.feature_page_not_found"))
}

/// Two pages share neither their key nor an address.
fn conflict(error: DbErr) -> Failure {
    let why = match error.sql_err() {
        // Every message says "duplicate key": the constraint tells which.
        Some(SqlErr::UniqueConstraintViolation(what)) if what.contains("pages_key") => {
            "api.feature_page_key_taken"
        }
        Some(SqlErr::UniqueConstraintViolation(_)) => "api.feature_page_slug_taken",
        _ => return error.into(),
    };
    Failure::refused(StatusCode::CONFLICT, &t(why))
}

fn shown(page: &Model, content: &Content) -> Value {
    json!({
        "id": page.id,
        "key": page.key,
        "slug": { "fr": page.slug_fr, "en": page.slug_en },
        "modules": page.modules.as_deref().unwrap_or_default(),
        "content": content,
        "published": page.published,
        "position": page.position,
        "updatedBy": page.updated_by,
        "createdAt": iso_date(&page.created_at),
        "updatedAt": iso_date(&page.updated_at),
        "missing": content.missing(),
    })
}

/// `GET /api/admin/feature-pages`: all of them, drafts included.
pub async fn read(Extension(engine): Extension<AEngine>, _: Admin) -> Result<Response, Failure> {
    let pages = Entity::find()
        .order_by_asc(Column::Position)
        .order_by_asc(Column::Key)
        .all(&engine.db)
        .await?;
    let pages: Vec<Value> = pages
        .iter()
        .map(|page| shown(page, &Content::read(&page.content)))
        .collect();
    Ok(Json(json!({
        "pages": pages,
        "rebuildConfigured": site_build::is_configured(),
        "modulesWithoutSeed": import::modules_without_draft(),
    }))
    .into_response())
}

/// `GET /api/public/feature-pages`: what the website shows, in its order.
pub async fn read_published(Extension(engine): Extension<AEngine>) -> Response {
    let pages = Entity::find()
        .filter(Column::Published.eq(true))
        .order_by_asc(Column::Position)
        .order_by_asc(Column::Key)
        .all(&engine.db)
        .await;
    let pages = match pages {
        Ok(pages) => pages,
        Err(error) => {
            // The website then keeps the pages of its last build.
            tracing::error!(%error, "pages du site illisibles");
            let why = t("api.feature_pages_unavailable");
            return Failure::refused(StatusCode::SERVICE_UNAVAILABLE, &why).into_response();
        }
    };
    let pages: Vec<Value> = pages
        .iter()
        // A module withdrawn from the product isn't shown anymore.
        .filter(|page| !modules::find(&page.key).is_some_and(|module| module.paused))
        .map(|page| (page, Content::read(&page.content)))
        // Published before a stricter rule: it must not break the website.
        .filter(|(_, content)| content.is_complete())
        .map(|(page, content)| {
            json!({
                "key": page.key,
                "slug": { "fr": page.slug_fr, "en": page.slug_en },
                "modules": page.modules.as_deref().unwrap_or_default(),
                "text": content,
            })
        })
        .collect();
    let pages = Json(json!({ "pages": pages }));
    ([(CACHE_CONTROL, "public, max-age=300")], pages).into_response()
}

/// A page's key: lowercase letters, digits and `_`.
fn key_in(body: &Value) -> Result<String, Failure> {
    let key = sent_values::text(body.get("key")).to_lowercase();
    let is_plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_';
    if key.is_empty() || key.len() > LONGEST_KEY || !key.bytes().all(is_plain) {
        return Err(refused(&t("api.feature_page_key_invalid")));
    }
    Ok(key)
}

/// A page's address in a language: words of letters and digits joined by `-`.
fn slug_in(sent: Option<&Value>, why: &str) -> Result<String, Failure> {
    let slug = sent_values::text(sent).to_lowercase();
    let is_word = |word: &str| {
        !word.is_empty()
            && word
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    };
    if slug.len() > LONGEST_SLUG || !slug.split('-').all(is_word) {
        return Err(refused(&t(why)));
    }
    Ok(slug)
}

fn modules_in(body: &Value) -> Vec<String> {
    let mut known = HashSet::new();
    let mut names = texts(body, "modules", MOST_MODULES, LONGEST_MODULE);
    names.retain(|name| known.insert(name.clone()));
    names
}

/// The place sent, when it is a whole number.
fn position_in(body: &Value) -> Option<i32> {
    let position = body.get("position")?.as_f64()?;
    let limits = f64::from(i32::MIN)..=f64::from(i32::MAX);
    (position.fract() == 0.0 && limits.contains(&position)).then_some(position as i32)
}

fn check_complete(content: &Content) -> Result<(), Failure> {
    let missing = content.missing();
    if missing.is_empty() {
        return Ok(());
    }
    let why = tf("api.feature_page_incomplete", &[&missing.join(", ")]);
    Err(refused(&why))
}

/// Writes in the journal what was done to a page.
async fn log(
    db: &ADb,
    admin: &Admin,
    (action, done): (&str, &str),
    page: &Model,
    content: &Content,
    metadata: Value,
) {
    let name = match content.fr.name.as_str() {
        "" => page.key.as_str(),
        name => name,
    };
    let decision = Decision {
        action,
        target_type: Some(TARGET),
        target_id: Some(&page.id),
        summary: format!("Page « {name} » {done}"),
        metadata: Some(metadata),
    };
    admin.log_named(db, decision).await;
}

/// `POST /api/admin/feature-pages`: `{ key, slug: { fr, en }, modules?,
/// content?, published?, position? }`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let key = key_in(&body)?;
    let content = Content::read(body.get("content").unwrap_or(&Value::Null));
    let is_published = body.get("published") == Some(&Value::Bool(true));
    if is_published {
        check_complete(&content)?;
    }
    let slug = body.get("slug").unwrap_or(&Value::Null);

    let page = ActiveModel {
        key: Set(key),
        slug_fr: Set(slug_in(slug.get("fr"), "api.feature_page_slug_fr_invalid")?),
        slug_en: Set(slug_in(slug.get("en"), "api.feature_page_slug_en_invalid")?),
        modules: Set(Some(modules_in(&body))),
        content: Set(json!(content)),
        published: Set(is_published),
        position: Set(position_in(&body).unwrap_or(0)),
        updated_by: Set(Some(admin.session.user_id.clone())),
        ..Default::default()
    }
    .insert(db)
    .await
    .map_err(conflict)?;

    if is_published {
        site_build::ask();
    }
    let metadata = json!({ "key": page.key, "published": page.published });
    let done = ("feature_page.create", "créée");
    log(db, &admin, done, &page, &content, metadata).await;
    let page = json!({ "page": shown(&page, &content) });
    Ok((StatusCode::CREATED, Json(page)).into_response())
}

/// `PUT /api/admin/feature-pages/{page_id}`: what the body leaves out stays as
/// it is. The key never changes.
pub async fn edit(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(PageInPath { page_id }): Path<PageInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let current = Entity::find_by_id(page_id).one(db).await?;
    let current = current.ok_or_else(not_found)?;

    let content = Content::read(body.get("content").unwrap_or(&current.content));
    let was_published = current.published;
    let is_published = match body.get("published") {
        Some(sent) => *sent == Value::Bool(true),
        None => was_published,
    };
    if is_published {
        check_complete(&content)?;
    }
    let slug = body.get("slug").unwrap_or(&Value::Null);
    let mut page: ActiveModel = current.into();
    if let Some(sent) = slug.get("fr") {
        page.slug_fr = Set(slug_in(Some(sent), "api.feature_page_slug_fr_invalid")?);
    }
    if let Some(sent) = slug.get("en") {
        page.slug_en = Set(slug_in(Some(sent), "api.feature_page_slug_en_invalid")?);
    }
    if body.get("modules").is_some() {
        page.modules = Set(Some(modules_in(&body)));
    }
    if let Some(position) = position_in(&body) {
        page.position = Set(position);
    }
    page.content = Set(json!(content));
    page.published = Set(is_published);
    page.updated_by = Set(Some(admin.session.user_id.clone()));

    let page = page.update(db).await.map_err(conflict)?;
    // A draft changes nothing on the website; a page just withdrawn does.
    if is_published || was_published {
        site_build::ask();
    }
    let metadata = json!({ "key": page.key, "published": page.published });
    let done = ("feature_page.update", "modifiée");
    log(db, &admin, done, &page, &content, metadata).await;
    Ok(Json(json!({ "page": shown(&page, &content) })).into_response())
}

/// `DELETE /api/admin/feature-pages/{page_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(PageInPath { page_id }): Path<PageInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(page_id))
        .exec_with_returning(db)
        .await?;
    let page = removed.into_iter().next().ok_or_else(not_found)?;

    if page.published {
        site_build::ask();
    }
    let content = Content::read(&page.content);
    let metadata = json!({ "key": page.key, "wasPublished": page.published });
    let done = ("feature_page.delete", "supprimée");
    log(db, &admin, done, &page, &content, metadata).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `POST /api/admin/feature-pages/import`: creates the pages of the modules
/// that have none.
pub async fn import(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let done = import::run(db, &admin.session.user_id).await?;
    if done.published > 0 {
        site_build::ask();
    }
    let result = json!({
        "created": done.created,
        "published": done.published,
        "skipped": done.skipped,
    });
    let decision = Decision {
        action: "feature_page.import",
        target_type: Some(TARGET),
        target_id: Some("registry"),
        summary: format!("{} page(s) importée(s)", done.created),
        metadata: Some(result.clone()),
    };
    admin.log_named(db, decision).await;
    Ok(Json(result).into_response())
}
