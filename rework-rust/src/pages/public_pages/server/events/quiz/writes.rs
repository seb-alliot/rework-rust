//! `POST /{guild_id}/quiz/{event_id}/{question_id}/answer`: what a member answers. The
//! page comes back with it.
use runique::{
    axum::http::Extensions,
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{TEMPLATE, Who, path_of, read_page};
use crate::{is_plain, server::is_server_id};
use base_auth::signed_in::SignedIn;
use base_web::{
    request::{JsonBody, VisitorIp},
    response::Failure,
};
use dashboard_frame::{economy::page_writes::sent_form_values, visit::member_visit::render_page};
use forms_user::QuizAnswer;
use guild_events::quiz_answers;
use tools::writing::translated_texts::text;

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
    carried: Extensions,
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
    let named = json!({ "guild_id": guild_id, "event_id": event_id });
    let body = json!({ "questionId": question_id, "optionIndex": sent["optionIndex"] });
    let name = member
        .as_ref()
        .ok()
        .map(|SignedIn(session)| session.username.clone());
    let engine_of_answer = Extension(engine.clone());
    let from = VisitorIp(visitor.0);
    quiz_answers::answer(
        engine_of_answer,
        from,
        path_of(named)?,
        member,
        JsonBody(body),
    )
    .await?;
    let who = Who::Player(name);
    let page = read_page(guild_id, &event_id, engine, visitor, carried, who).await;
    Ok(render_page(request, TEMPLATE, None, "quiz", &page))
}
