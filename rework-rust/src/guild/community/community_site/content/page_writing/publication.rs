//! What the public sees of a page: taking it back, publishing it later, and showing its
//! draft before that. Publishing it now stays with the bot, which announces it.
use runique::{
    chrono::TimeDelta,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::ActiveValue::Unchanged,
};

use crate::{
    SiteMember,
    audience::public_copy,
    content::{
        pages::{PageInPath, editable_page},
        previews,
    },
    refused,
};
use base_database::db::now;
use base_settings::SETTINGS;
use base_web::{
    request::JsonBody,
    response::{Failure, done},
};
use base_writing::{format::IsoDate, sent_values::date_in};
use entities_websites::site_page::ActiveModel;

/// The clock of the member may be a little late.
const LATE_BY: TimeDelta = TimeDelta::seconds(60);
const PLANNED_WITHIN: TimeDelta = TimeDelta::days(366);

/// `POST /pages/{page_id}/unpublish`: the page is a draft again.
pub async fn unpublish(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(PageInPath { page_id }): Path<PageInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    editable_page(db, &member, &page_id).await?;
    let taken_back = ActiveModel {
        id: Unchanged(page_id),
        published_at: Set(None),
        published_content: Set(None),
        search_text: Set(String::new()),
        has_unpublished_changes: Set(true),
        ..Default::default()
    };
    taken_back.update(db).await?;
    public_copy::forget(&engine, &member.guild_id).await;
    Ok(done())
}

/// `POST /pages/{page_id}/schedule`: publishes the draft at the date `at`, or no longer
/// does without one.
pub async fn schedule(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(PageInPath { page_id }): Path<PageInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    editable_page(db, &member, &page_id).await?;
    let at = match sent.get("at") {
        None | Some(Value::Null) => None,
        Some(at) => {
            let within = now() - LATE_BY..=now() + PLANNED_WITHIN;
            let at = at.as_str().and_then(date_in);
            let at = at.filter(|at| within.contains(at));
            Some(at.ok_or_else(|| refused(StatusCode::BAD_REQUEST, "invalid_date"))?)
        }
    };
    let planned = ActiveModel {
        id: Unchanged(page_id),
        scheduled_at: Set(at),
        ..Default::default()
    };
    planned.update(db).await?;
    Ok(Json(json!({ "scheduledAt": at.map(IsoDate) })).into_response())
}

/// `POST /pages/{page_id}/preview`: a link that shows the draft to whoever has it.
pub async fn preview(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(PageInPath { page_id }): Path<PageInPath>,
) -> Result<Response, Failure> {
    let (site, _) = editable_page(&engine.db, &member, &page_id).await?;
    let Some(preview) = previews::of_page(&page_id) else {
        return Err(refused(StatusCode::INTERNAL_SERVER_ERROR, "internal"));
    };
    let url = format!(
        "{}/s/{}/preview/{}",
        SETTINGS.dashboard_url, site.slug, preview.token
    );
    let link = json!({ "url": url, "expiresAt": IsoDate(preview.ends_at) });
    Ok(Json(link).into_response())
}
