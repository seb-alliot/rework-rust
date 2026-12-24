//! What the page changes. The bot publishes the rules and the message of the identity
//! check; the rest is written here.
mod articles;
mod identity_check;

use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{PATH, show};
use articles::article_id;
use base::common::web::{request::JsonBody, response::Failure};
use guild_core::access::Own;
use guild_moderation::regulation::article_changes;
use guild_settings as settings;
use pages_core::dashboard::{
    communication::answers::{failure_text, written_by},
    shared::{
        answers::route_answers::path_with,
        forms::htmx_forms::{is_from_htmx, refused, saying_failed, with_failure_message},
        page::{member_visit::Visit, opened_page::OpenedPage},
        writing::translated_texts::text,
    },
};

pub use articles::{
    add_article, change_article, choose_channel, order_articles, publish, save_article,
};
pub use identity_check::{
    check_identity, choose_role, deploy_identity, save_captcha, switch_acceptance,
};

/// Writes what is `sent` in the article of the address.
async fn change(visit: &Visit, request: &Page, sent: Value) -> Result<Value, Failure> {
    let id = path_with("article_id", article_id(request))?;
    let member = Own(visit.member.clone());
    written_by(article_changes::change(
        visit.engine(),
        member,
        id,
        JsonBody(sent),
    ))
    .await
}

/// Writes one of the settings of the server.
async fn save_setting(visit: &Visit, sent: Result<Value, Failure>) -> Result<Value, Failure> {
    let sent = JsonBody(sent?);
    written_by(settings::save_settings(
        visit.engine(),
        visit.member.clone(),
        sent,
    ))
    .await
}

/// The tab the form was sent from, which says `said`; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Failure>,
    said: &str,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &opened.address()).await);
    }
    let said = text(said);
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    let page = show(engine, visit, request, &opened.tab).await?;
    Ok(with_failure_message(page, &said))
}

/// The same for what is written as soon as it is picked or moved: refused, the tab
/// shows again what is saved.
async fn answer_to_field(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Failure>,
    said: &str,
) -> Result<Response, Failure> {
    match written {
        Err(failure) if is_from_htmx(&request.headers) => {
            let opened = OpenedPage::of(visit, &request, PATH);
            let why = failure_text(failure).await;
            let page = show(engine, visit, request, &opened.tab).await?;
            Ok(saying_failed(page, &why))
        }
        written => answer(engine, visit, request, written, said).await,
    }
}
