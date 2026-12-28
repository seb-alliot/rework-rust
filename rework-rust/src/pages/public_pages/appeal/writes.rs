//! What the member sends: their appeal, or what the staff asked them. The bot checks what
//! they may contest.
use runique::{
    axum::http::{Method, request::Parts},
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{AppealPage, InPath, page_content::Done};
use base_auth::signed_in::SignedIn;
use base_bot::relay::send_to_bot;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::{economy::page_writes::sent_form_values, visit::member_visit::render_page};
use forms_user::{Appeal, AppealResponse};
use tools::{answers::refusal_texts::refused_by_bot, writing::translated_texts::text};

const PART: &str = "pages/public_appeal/_content.html";

/// `POST /appeal/{guild_id}/submit`
pub async fn submit(
    Path(InPath { guild_id }): Path<InPath>,
    member: Result<SignedIn, Response>,
    parts: Parts,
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
    send(&parts, &guild_id, "submit", &body).await?;
    let page = AppealPage::read(&parts, guild_id, member, &picked, Done::Sent).await;
    Ok(render_page(request, PART, None, "appeal", &page))
}

/// `POST /appeal/{guild_id}/respond`
pub async fn respond(
    Path(InPath { guild_id }): Path<InPath>,
    member: Result<SignedIn, Response>,
    parts: Parts,
    request: Page,
) -> Result<Response, Failure> {
    let sent = sent_form_values::<AppealResponse>(&request).await?;
    send(&parts, &guild_id, "info-response", &sent).await?;
    let page = AppealPage::read(&parts, guild_id, member, &[], Done::Answered).await;
    Ok(render_page(request, PART, None, "appeal", &page))
}

async fn send(parts: &Parts, guild_id: &str, what: &str, body: &Value) -> Result<(), Failure> {
    if !is_discord_id(guild_id) {
        let why = text("pa_unavailable");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let path = format!("/api/public/appeal/{guild_id}/{what}");
    let sent = send_to_bot(parts, Method::POST, &path, body).await;
    sent.map(|_| ()).map_err(refused_by_bot)
}
