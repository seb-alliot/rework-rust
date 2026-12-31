//! What the panel of `/setup` sends: the language of the bot's texts, which it writes
//! itself, and the channels, the roles and the modules to lay out. Its script says how it went.
use runique::{http::request::Request as Page, prelude::*};

use super::PATH;
use base_web::response::Failure;
use dashboard_frame::visit::{member_visit::Visit, opened_page::OpenedPage};
use forms_server_settings::{BotLanguage, ServerLayout};
use tools::forms::htmx_forms::{is_from_htmx, refused, why_refused};

/// `POST /setup/language`
pub async fn save_language(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = request.form::<BotLanguage>(BotLanguage::NAME);
    let language = match ValidationForm::try_form(form, &request).await {
        // None is that of the Discord server.
        Ok(form) => form.into_form().cleaned::<String>("language"),
        Err(form) => {
            return answer_for_script(&visit, &request, Err(why_refused(form.forms()))).await;
        }
    };
    let Extension(engine) = visit.engine();
    let saved = guild_bot_language::save(&engine, visit.guild_id(), language.as_deref());
    let answer = saved.await.map(|answer| Json(answer).into_response());
    answer_for_script(&visit, &request, answer).await
}

/// `POST /setup/apply`: a setup that stopped says in its refusal what it had made.
pub async fn lay_out(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = request.form::<ServerLayout>(ServerLayout::NAME);
    let sent = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form().sent(),
        Err(form) => {
            return answer_for_script(&visit, &request, Err(why_refused(form.forms()))).await;
        }
    };
    let laid = guild_server_template::lay_out(&visit.engine(), &visit.member, sent).await;
    let answer = laid.map(Json).into_response();
    answer_for_script(&visit, &request, Ok(answer)).await
}

/// The answer as it is, for the script of the page.
async fn answer_for_script(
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
