//! What the page changes. The bot writes the articles, as it posts them on Discord; what
//! stays off Discord is written here (`guild::news::changes`).
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
    success,
};

use super::{Asked, CHANNELS_TAB, PATH, show};
use base::common::web::response::Failure;
use guild_news::{
    changes,
    formulaires::{ArticleContent, CategoryLink},
};
use pages_core::dashboard::{
    communication::answers::ask_bot,
    shared::{
        forms::htmx_forms::{
            check_action, is_from_htmx, leaving_for, moved_to, refused, telling_in_page,
            why_refused,
        },
        page::{
            member_visit::{OwnVisit, Visit},
            page_links::link_to,
        },
        writing::translated_texts::text,
    },
};

/// `POST /news/articles/new`
pub async fn create_article(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = send_article(&visit, &request, Method::POST, PATH).await;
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
            let path = format!("{PATH}/{}", urlencoding::encode(&id));
            let written = send_article(&visit, &request, Method::PATCH, &path).await;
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

async fn send_article(
    visit: &Visit,
    request: &Page,
    method: Method,
    path: &str,
) -> Result<(), Failure> {
    let form = request.form::<ArticleContent>(ArticleContent::NAME);
    let sent: Value = match ValidationForm::try_form(form, request).await {
        Ok(form) => form.into_form().body(),
        Err(form) => return Err(why_refused(form.forms())),
    };
    ask_bot(visit, method, path, &sent).await.map(|_| ())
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
