//! `POST /{guild_id}/quiz/{event_id}/{question_id}/answer`: what a member answers, which
//! the bot checks and counts. The page comes back with it.
use runique::{
    axum::http::{Method, request::Parts},
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{TEMPLATE, Who, read_page};
use crate::{is_plain, server::is_server_id};
use base_auth::signed_in::SignedIn;
use base_bot::relay::send_to_bot;
use base_web::{request::VisitorIp, response::Failure};
use dashboard_frame::{economy::page_writes::sent_form_values, visit::member_visit::render_page};
use forms_user::QuizAnswer;
use tools::{answers::refusal_texts::refused_by_bot, writing::translated_texts::text};

#[derive(Deserialize)]
pub struct InPath {
    guild_id: String,
    event_id: String,
    question_id: String,
}

pub async fn answer(
    Path(path): Path<InPath>,
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    member: Result<SignedIn, Response>,
    parts: Parts,
    request: Page,
) -> Result<Response, Failure> {
    let InPath {
        guild_id,
        event_id,
        question_id,
    } = path;
    if !is_server_id(&guild_id) || !is_plain(&event_id) {
        let why = text("qz_missing_title");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let sent = sent_form_values::<QuizAnswer>(&request).await?;
    let api = format!("/api/public/guilds/{guild_id}/quizzes/{event_id}/answer");
    let body = json!({ "questionId": question_id, "optionIndex": sent["optionIndex"] });
    send_to_bot(&parts, Method::POST, &api, &body)
        .await
        .map_err(refused_by_bot)?;
    let name = member
        .ok()
        .map(|SignedIn(session)| session.username.clone());
    let who = Who::Player(name);
    let page = read_page(guild_id, &event_id, engine, visitor, parts.headers, who).await;
    Ok(render_page(request, TEMPLATE, None, "quiz", &page))
}
