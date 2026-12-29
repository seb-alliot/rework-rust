//! What the page changes. The rules are in `guild_suggestions`.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{Asked, MODULE, PATH, show};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    community::bot_deeds::done_by,
    staff::answers::{answer_of_write, named},
    visit::{
        member_visit::{OwnVisit, Visit},
        opened_page::OpenedPage,
    },
};
use guild_core::access::Own;
use guild_suggestions::{
    decisions,
    formulaires::{SuggestionDecision, SuggestionSettings},
    settings_changes, staff_actions,
};
use tools::{
    answers::route_answers::path_with,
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
            let member = visit.member.clone();
            let saved = settings_changes::save(visit.engine(), member, JsonBody(sent));
            done_by(saved).await.map(drop)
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
    let id = named(&request, "suggestion_id");
    let (written, said) = match request.get_path("deed") {
        Some("decide") => {
            let form = request.form::<SuggestionDecision>(SuggestionDecision::NAME);
            let written = match ValidationForm::try_form(form, &request).await {
                Ok(form) => {
                    let sent = form.into_form().body();
                    let member = Own(visit.member.clone());
                    let id = path_with("suggestion_id", &id)?;
                    let decided = decisions::resolve(visit.engine(), member, id, JsonBody(sent));
                    done_by(decided).await.map(drop)
                }
                Err(form) => Err(why_refused(form.forms())),
            };
            (written, "api_ok_resolve_suggestion")
        }
        Some("delete") => {
            check_action(&request).await?;
            let id = path_with("suggestion_id", &id)?;
            let removed = staff_actions::remove(visit.engine(), visit.member.clone(), id);
            let written = done_by(removed).await.map(drop);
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

/// `POST /suggestions/messages/refresh`: it goes on once answered, and the page stays as
/// it is.
pub async fn refresh_messages(
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let opened = OpenedPage::of(&visit, &request, PATH);
    let started = staff_actions::refresh(visit.engine(), visit.member.clone());
    let started = match done_by(started).await {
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
