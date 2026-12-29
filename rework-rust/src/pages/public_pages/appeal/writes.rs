//! What the member sends: their appeal, or what the staff asked them.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{AppealPage, InPath, page_content::Done};
use base_auth::{session::Session, signed_in::SignedIn};
use base_web::{request::VisitorIp, response::Failure};
use base_writing::format::is_discord_id;
use dashboard_frame::{economy::page_writes::sent_form_values, visit::member_visit::render_page};
use forms_user::{Appeal, AppealResponse};
use guild_moderation::ban_appeals::of_members;
use tools::writing::translated_texts::text;

const PART: &str = "pages/public_appeal/_content.html";

/// `POST /appeal/{guild_id}/submit`
pub async fn submit(
    Path(InPath { guild_id }): Path<InPath>,
    member: Result<SignedIn, Response>,
    visitor: VisitorIp,
    Extension(engine): Extension<AEngine>,
    request: Page,
) -> Result<Response, Failure> {
    let sent = sent_form_values::<Appeal>(&request).await?;
    // What the member says of each sanction they contest, by its id.
    let statements = &sent["statements"];
    let picked: Vec<String> = statements
        .as_object()
        .map(|said| said.keys().cloned().collect())
        .unwrap_or_default();
    let body = json!({ "data": sent["answers"], "sanctionIds": picked, "statements": statements });
    let db = &engine.db;
    of_members::take(db, known(&guild_id)?, &visitor, signed_in(&member), &body).await?;
    let page = AppealPage::read(db, guild_id, member, &picked, Done::Sent).await;
    Ok(render_page(request, PART, None, "appeal", &page))
}

/// `POST /appeal/{guild_id}/respond`
pub async fn respond(
    Path(InPath { guild_id }): Path<InPath>,
    member: Result<SignedIn, Response>,
    visitor: VisitorIp,
    Extension(engine): Extension<AEngine>,
    request: Page,
) -> Result<Response, Failure> {
    let sent = sent_form_values::<AppealResponse>(&request).await?;
    let db = &engine.db;
    of_members::take_answer(db, known(&guild_id)?, &visitor, signed_in(&member), &sent).await?;
    let page = AppealPage::read(db, guild_id, member, &[], Done::Answered).await;
    Ok(render_page(request, PART, None, "appeal", &page))
}

/// The page knows the server under an address it can't open.
fn known(guild_id: &str) -> Result<Option<String>, Failure> {
    if is_discord_id(guild_id) {
        return Ok(Some(guild_id.to_string()));
    }
    let why = text("pa_unavailable");
    Err(Failure::refused(StatusCode::NOT_FOUND, &why))
}

/// The page is drawn again for the member once what they sent is taken.
fn signed_in(member: &Result<SignedIn, Response>) -> Option<Arc<Session>> {
    member
        .as_ref()
        .ok()
        .map(|SignedIn(session)| session.clone())
}
