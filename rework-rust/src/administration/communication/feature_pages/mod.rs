//! `/api/admin/feature-pages`: the pages of Kotbo's website, one for each
//! feature, in French and in English. The website reads the published ones
//! when it is built, at `/api/public/feature-pages`.
//!
//! A draft may be unfinished. A published page is complete in both languages:
//! half an empty page would serve worse than none.
mod answers;
mod import;
mod listed;
mod sent_page;
mod site_build;
mod text;

pub use answers::{
    AddedPage, FeaturePagesAnswer, ListedPage, ListedPageSlug, PageAnswer, PagesAnswer, ShownPage,
};
pub use listed::read_listed;
use runique::{
    axum::http::header::CACHE_CONTROL,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use self::text::Content;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::iso_date;
use bot_administrators::{Admin, Decision};
use entities_settings::feature_page::{ActiveModel, Column, Entity, Model};
use guild_core::modules;
use sent_page::{check_complete, conflict, key_in, modules_in, position_in, slug_in};

const TARGET: &str = "feature_page";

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

fn shown<'a>(page: &'a Model, content: &'a Content) -> ShownPage<'a> {
    ShownPage {
        id: &page.id,
        key: &page.key,
        slug: ListedPageSlug {
            fr: &page.slug_fr,
            en: &page.slug_en,
        },
        modules: page.modules.as_deref().unwrap_or_default(),
        content,
        published: page.published,
        position: page.position,
        updated_by: page.updated_by.as_deref(),
        created_at: iso_date(&page.created_at),
        updated_at: iso_date(&page.updated_at),
        missing: content.missing(),
    }
}

/// `GET /api/admin/feature-pages`: all of them, drafts included.
pub async fn read(Extension(engine): Extension<AEngine>, _: Admin) -> Result<Response, Failure> {
    let pages = Entity::find()
        .order_by_asc(Column::Position)
        .order_by_asc(Column::Key)
        .all(&engine.db)
        .await?;
    let contents: Vec<Content> = pages
        .iter()
        .map(|page| Content::read(&page.content))
        .collect();
    let pages = pages.iter().zip(&contents);
    let pages = pages.map(|(page, content)| shown(page, content)).collect();
    Ok(Json(FeaturePagesAnswer {
        pages,
        rebuild_configured: site_build::is_configured(),
        modules_without_seed: import::modules_without_draft(),
    })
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
    let pages: Vec<_> = pages
        .iter()
        // A module withdrawn from the product isn't shown anymore.
        .filter(|page| !modules::find(&page.key).is_some_and(|module| module.paused))
        .map(|page| (page, Content::read(&page.content)))
        // Published before a stricter rule: it must not break the website.
        .filter(|(_, content)| content.is_complete())
        .map(|(page, content)| ListedPage {
            key: &page.key,
            slug: ListedPageSlug {
                fr: &page.slug_fr,
                en: &page.slug_en,
            },
            modules: page.modules.as_deref().unwrap_or_default(),
            text: content,
        })
        .collect();
    let pages = Json(PagesAnswer { pages });
    ([(CACHE_CONTROL, "public, max-age=300")], pages).into_response()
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
    let page = AddedPage {
        page: shown(&page, &content),
    };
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
    Ok(Json(PageAnswer {
        page: shown(&page, &content),
    })
    .into_response())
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
