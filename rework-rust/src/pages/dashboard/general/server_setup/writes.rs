//! What the panel of `/setup` sends, both to the bot: the language of its texts, and the
//! channels, the roles and the modules to lay out. Its script says how it went.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::PATH;
use crate::{
    bot::relay::forward_to_bot,
    common::response::Failure,
    formulaires::server_settings::{BotLanguage, ServerLayout},
    pages::dashboard::shared::{
        htmx_forms::{is_from_htmx, refused, why_refused},
        member_visit::Visit,
        opened_page::OpenedPage,
    },
};

/// `POST /setup/language`
pub async fn save_language(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = request.form::<BotLanguage>(BotLanguage::NAME);
    let sent = match ValidationForm::try_form(form, &request).await {
        // None is that of the Discord server.
        Ok(form) => json!({ "language": form.into_form().cleaned::<String>("language") }),
        Err(form) => return said(&visit, &request, Err(why_refused(form.forms()))).await,
    };
    let asked = visit.request_with(Method::PATCH, "/language", &sent);
    said(&visit, &request, Ok(forward_to_bot(asked).await)).await
}

/// `POST /setup/apply`: a setup that stopped says in its refusal what it had made.
pub async fn lay_out(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = request.form::<ServerLayout>(ServerLayout::NAME);
    let sent = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form().sent(),
        Err(form) => return said(&visit, &request, Err(why_refused(form.forms()))).await,
    };
    let asked = visit.request_with(Method::POST, "/server-template/apply", &sent);
    said(&visit, &request, Ok(forward_to_bot(asked).await)).await
}

/// The bot's own answer, for the script of the page.
async fn said(
    visit: &Visit,
    request: &Page,
    answer: Result<Response, Failure>,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, request, PATH);
    Ok(match answer {
        Ok(answer) if is_from_htmx(&request.headers) => answer,
        Ok(_) => opened.again(request, "").await,
        Err(failure) => refused(request, failure, &opened.address()).await,
    })
}
