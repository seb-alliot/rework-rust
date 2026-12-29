//! What the page changes. The rules are in `guild_news`.
use runique::{http::request::Request as Page, prelude::*, success};

use super::{Asked, CHANNELS_TAB, PATH, show};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    communication::answers::written_by,
    visit::member_visit::{OwnVisit, Visit},
};
use guild_core::access::Own;
use guild_news::{
    articles, changes,
    formulaires::{ArticleContent, CategoryLink},
};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{
        check_action, is_from_htmx, leaving_for, moved_to, refused, telling_in_page, why_refused,
    },
    page::page_links::link_to,
    writing::translated_texts::text,
};

/// `POST /news/articles/new`
pub async fn create_article(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match article_in(&request).await {
        Ok(sent) => {
            let member = Own(visit.member.clone());
            written_by(articles::create(visit.engine(), member, sent)).await
        }
        Err(failure) => Err(failure),
    };
    let written = written.map(drop);
    answer(&engine, &visit, request, written, "", "news_toast_created").await
}

/// `POST /news/articles/{article_id}/{deed}`: `save` or `remove`.
pub async fn change_article(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = request
        .get_path("article_id")
        .unwrap_or_default()
        .to_string();
    let (written, said) = match request.get_path("deed") {
        Some("save") => {
            let written = save_article(&visit, &request, &id).await;
            (written, "news_toast_updated")
        }
        Some("remove") => {
            let written = match check_action(&request).await {
                Ok(()) => changes::remove_article(&engine, &visit.member, &id).await,
                Err(failure) => Err(failure),
            };
            (written, "news_toast_article_deleted")
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written, "", said).await
}

/// `POST /news/configs/new`
pub async fn link_category(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<CategoryLink>(CategoryLink::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let link = form.into_form();
            changes::link_category(
                &engine,
                &visit.member,
                link.category(),
                link.subcategory(),
                link.channel_id(),
            )
            .await
            .map(drop)
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let said = "news_toast_config_saved";
    answer(&engine, &visit, request, written, CHANNELS_TAB, said).await
}

/// `POST /news/configs/{link_id}/remove`
pub async fn unlink_category(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = request.get_path("link_id").unwrap_or_default().to_string();
    let written = match check_action(&request).await {
        Ok(()) => changes::unlink_category(&engine, &visit.member, &id).await,
        Err(failure) => Err(failure),
    };
    let said = "news_toast_config_deleted";
    answer(&engine, &visit, request, written, CHANNELS_TAB, said).await
}

async fn save_article(visit: &Visit, request: &Page, id: &str) -> Result<(), Failure> {
    let sent = article_in(request).await?;
    let id = path_with("article_id", id)?;
    let member = Own(visit.member.clone());
    let changed = articles::change(visit.engine(), member, id, sent);
    written_by(changed).await.map(drop)
}

/// The article written, as the routes read it.
async fn article_in(request: &Page) -> Result<JsonBody, Failure> {
    let form = request.form::<ArticleContent>(ArticleContent::NAME);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => Ok(JsonBody(form.into_form().body())),
        Err(form) => Err(why_refused(form.forms())),
    }
}

/// What a notification says beside the page, which says `said`; a removal has none.
fn notified(said: &str) -> Vec<String> {
    let notified = match said {
        "news_toast_created" => "api_ok_create_news",
        "news_toast_updated" => "api_ok_update_news",
        "news_toast_config_saved" => "api_ok_create_news_category_config",
        _ => return Vec::new(),
    };
    vec![text(notified)]
}

/// The list of the tab `tab`, which says `said`; or why it was refused, what is written
/// staying there.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<(), Failure>,
    tab: &str,
    said: &str,
) -> Result<Response, Failure> {
    let list = link_to(
        visit.guild_id(),
        format!("{PATH}/{tab}").trim_end_matches('/'),
    );
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &list).await);
    }
    let (said, notified) = (text(said), notified(said));
    if !is_from_htmx(&request.headers) {
        success!(request.notices => said);
        return Ok(leaving_for(&request, &list));
    }
    let page = show(engine, visit, request, tab, &Asked::default()).await?;
    Ok(telling_in_page(moved_to(page, &list), &said, &notified))
}
