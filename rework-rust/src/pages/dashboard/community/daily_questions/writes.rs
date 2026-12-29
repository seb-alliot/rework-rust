//! What the page changes, saved by the rules of `guild_daily_questions`.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{PATH, show};
use base_web::response::Failure;
use dashboard_frame::{
    communication::answers::written_by,
    visit::{member_visit::Visit, opened_page::OpenedPage},
};
use guild_daily_questions::{
    formulaires::{NewQuestion, SeriesDetails},
    questions, series_changes,
};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{check_action, is_from_htmx, refused, saved_form},
};

/// `POST /daily-questions/series/new`
pub async fn create_series(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let saved = save_series(&engine, &visit, &request, None).await;
    answer(&engine, &visit, request, saved).await
}

/// `POST /daily-questions/series/{series_id}/{deed}`: `save`, `ask` a question in it, or
/// `remove`.
pub async fn change_series(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let id = request
        .get_path("series_id")
        .unwrap_or_default()
        .to_string();
    let written = match request.get_path("deed") {
        Some("save") => save_series(&engine, &visit, &request, Some(&id)).await,
        Some("ask") => {
            let sent = request.form::<NewQuestion>(NewQuestion::NAME);
            let added = questions::add_sent(&engine, &visit.member, &id, sent, &request);
            written_by(added).await
        }
        Some("remove") => remove_series(&visit, &request, &id).await,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written).await
}

/// `POST /daily-questions/questions/{question_id}/{deed}`: `approve` or `remove`.
pub async fn act_on_question(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("question_id").unwrap_or_default();
    let named = path_with("question_id", id)?;
    let (bot, member) = (visit.engine(), visit.member.clone());
    let written = match request.get_path("deed") {
        Some("approve") => written_by(questions::approve(bot, member, named)).await,
        Some("remove") => written_by(questions::remove(bot, member, named)).await,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written).await
}

async fn save_series(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    id: Option<&str>,
) -> Result<Value, Failure> {
    let sent = request.form::<SeriesDetails>(SeriesDetails::NAME);
    let saved = series_changes::save_sent(engine, &visit.member, id, sent, request);
    written_by(saved).await
}

async fn remove_series(visit: &Visit, request: &Page, id: &str) -> Result<Value, Failure> {
    check_action(request).await?;
    let named = path_with("series_id", id)?;
    let removed = series_changes::remove(visit.engine(), visit.member.clone(), named);
    written_by(removed).await
}

/// The page as it is now, a window that was saved being closed; or why it was refused,
/// the window staying open.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Failure>,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &opened.address()).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, "").await);
    }
    Ok(saved_form(show(engine, visit, request).await?))
}
