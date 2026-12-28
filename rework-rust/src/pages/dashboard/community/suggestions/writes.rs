//! What the page changes: by the bot, which edits its messages on Discord, but for the
//! doing lists a suggestion is pinned in.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, MODULE, PATH, show};
use base_web::response::Failure;
use dashboard_frame::{
    community::bot_deeds::ask_bot,
    staff::answers::{answer_of_write, named},
    visit::{
        member_visit::{OwnVisit, Visit},
        opened_page::OpenedPage,
    },
};
use guild_suggestions::formulaires::{SuggestionDecision, SuggestionSettings};
use tools::{
    forms::htmx_forms::{check_action, is_from_htmx, refused, why_refused, with_failure_message},
    writing::translated_texts::{text, text_with},
};

/// `POST /suggestions/settings`
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    if request.get_path("tab") != Some("settings") {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let form = request.form::<SuggestionSettings>(SuggestionSettings::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = Value::Object(form.into_form().settings());
            let path = format!("{PATH}/config");
            ask_bot(&visit, Method::PATCH, &path, &sent).await.map(drop)
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let said = "api_ok_update_suggestions_config";
    answer(&engine, &visit, request, written, said).await
}

/// `POST /suggestions/items/{suggestion_id}/{deed}`: `decide` or `delete`.
pub async fn change_suggestion(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = request.get_path("suggestion_id").unwrap_or_default();
    let path = format!("{PATH}/{}", urlencoding::encode(id));
    let (written, said) = match request.get_path("deed") {
        Some("decide") => {
            let form = request.form::<SuggestionDecision>(SuggestionDecision::NAME);
            let written = match ValidationForm::try_form(form, &request).await {
                Ok(form) => {
                    let sent = form.into_form().body();
                    ask_bot(&visit, Method::POST, &format!("{path}/resolve"), &sent)
                        .await
                        .map(drop)
                }
                Err(form) => Err(why_refused(form.forms())),
            };
            (written, "api_ok_resolve_suggestion")
        }
        Some("delete") => {
            check_action(&request).await?;
            let written = ask_bot(&visit, Method::DELETE, &path, &json!({}))
                .await
                .map(drop);
            (written, "api_ok_delete_suggestion")
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written, said).await
}

/// `POST /suggestions/items/{suggestion_id}/pins/{list_id}`: in a doing list.
pub async fn pin(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (id, list_id) = (named(&request, "suggestion_id"), named(&request, "list_id"));
    let pinned = answer_of_write(list_pins::pin(&visit, &list_id, MODULE, &id)).await;
    answer(&engine, &visit, request, pinned.map(drop), "").await
}

/// `POST /suggestions/items/{suggestion_id}/pins/{list_id}/{pin_id}/remove`.
pub async fn unpin(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (list_id, pin_id) = (named(&request, "list_id"), named(&request, "pin_id"));
    let removed = answer_of_write(list_pins::unpin(&visit, &list_id, &pin_id)).await;
    answer(&engine, &visit, request, removed.map(drop), "").await
}

/// `POST /suggestions/messages/refresh`: the bot goes on once it has answered, and the
/// page stays as it is.
pub async fn refresh_messages(
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let opened = OpenedPage::of(&visit, &request, PATH);
    let path = format!("{PATH}/refresh");
    let started = match ask_bot(&visit, Method::POST, &path, &json!({})).await {
        Ok(started) => started,
        Err(failure) => return Ok(refused(&request, failure, &opened.address()).await),
    };
    let count = started["total"].as_i64().unwrap_or_default().to_string();
    let said = text_with("suggestions_refresh_started", &[("count", &count)]);
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    Ok(with_failure_message(
        StatusCode::NO_CONTENT.into_response(),
        &said,
    ))
}

/// The tab the form was sent from, which says `said` unless it is empty; or why it was
/// refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<(), Failure>,
    said: &str,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &opened.address()).await);
    }
    let said = if said.is_empty() {
        String::new()
    } else {
        text(said)
    };
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    let asked = opened.asked::<Asked>();
    let page = show(engine, visit, request, &opened.tab, &asked).await?;
    Ok(if said.is_empty() {
        page
    } else {
        with_failure_message(page, &said)
    })
}
