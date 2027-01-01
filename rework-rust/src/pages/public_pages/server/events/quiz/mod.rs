//! `/{guild_id}/quiz/{event_id}`: a quiz on the web beside its message on
//! Discord, where the signed-in members answer as they do there; and
//! `…/presentation`, the same for a big screen, which takes no answer.
mod bot_answers;
mod page_content;
pub mod writes;

use runique::{
    axum::{extract::Request, http::Extensions},
    prelude::{serde_json::json, *},
};

use crate::{
    is_plain,
    server::{open_public_page, rendered},
};
use base_auth::signed_in::SignedIn;
use base_web::request::VisitorIp;
use bot_answers::Answer;
use guild_events::public_quiz;
use page_content::QuizPage;
use tools::answers::route_answers::{path_of, read_answer_or_why};

const TEMPLATE: &str = "pages/public_server/event_quiz.html";

const TEXTS: &[&str] = &[
    "common_retry",
    "ev_status_completed",
    "qz_answer_failed",
    "qz_answer_saved",
    "qz_join_hint",
    "qz_login_cta",
    "qz_login_desc",
    "qz_login_title",
    "qz_ranking_empty",
    "qz_waiting_desc",
    "qz_waiting_title",
    "tn_live",
    "tn_powered_by",
];

#[derive(Deserialize)]
pub struct InPath {
    guild_id: String,
    event_id: String,
}

type Signed = Result<SignedIn, Response>;

pub async fn quiz(
    path: Path<InPath>,
    engine: Extension<AEngine>,
    visitor: VisitorIp,
    carried: Extensions,
    member: Signed,
    request: Request,
) -> Response {
    let member = member
        .ok()
        .map(|SignedIn(session)| session.username.clone());
    let who = Who::Player(member);
    shown(path, engine, visitor, carried, who, request).await
}

pub async fn presentation(
    path: Path<InPath>,
    engine: Extension<AEngine>,
    visitor: VisitorIp,
    carried: Extensions,
    request: Request,
) -> Response {
    shown(path, engine, visitor, carried, Who::Screen, request).await
}

/// Who looks at the page.
enum Who {
    /// By name, once signed in.
    Player(Option<String>),
    Screen,
}

async fn shown(
    Path(InPath { guild_id, event_id }): Path<InPath>,
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    carried: Extensions,
    who: Who,
    request: Request,
) -> Response {
    if !is_plain(&event_id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let request = match open_public_page(&engine, &guild_id, None, request).await {
        Ok(request) => request,
        Err(answer) => return answer,
    };
    let page = read_page(guild_id, &event_id, engine, visitor, carried, who).await;
    rendered(request, TEMPLATE, "quiz", &page).await
}

async fn read_page(
    guild_id: String,
    event_id: &str,
    engine: AEngine,
    visitor: VisitorIp,
    carried: Extensions,
    who: Who,
) -> QuizPage {
    let named = json!({ "guild_id": guild_id, "event_id": event_id });
    let answer = read_answer_or_why::<Answer>(async move {
        let path = path_of(named)?;
        public_quiz::read(Extension(engine), visitor, carried, path).await
    })
    .await;
    QuizPage::of(guild_id, event_id, answer, who)
}
