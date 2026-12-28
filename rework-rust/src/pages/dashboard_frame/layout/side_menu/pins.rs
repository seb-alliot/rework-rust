//! `POST /dashboard/{guild_id}/pins`: the star of a page in the menu.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use crate::{
    economy::page_writes::{answer_of_write, sent_form_values},
    visit::member_visit::Visit,
};
use base_web::{request::JsonBody, response::Failure};
use form_shared::menu_pin::MenuPin;
use guild_settings::save_settings;
use tools::forms::{htmx_forms::refused, htmx_places::page_again};

/// The menu of a computer is drawn again with its page: the pages are in the order they
/// were pinned. That of a phone, which says what it wants, already shows it.
pub async fn pin(visit: Visit, request: Page) -> Response {
    match change(&visit, &request).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => page_again(),
        Err(failure) => {
            let home = format!("/dashboard/{}", visit.guild_id());
            refused(&request, failure, &home).await
        }
    }
}

/// Whether the page already shows it.
async fn change(visit: &Visit, request: &Page) -> Result<bool, Failure> {
    let sent = sent_form_values::<MenuPin>(request).await?;
    let page = sent["page"].as_str().unwrap_or_default();
    let wanted = sent["pinned"].as_str().map(|pinned| pinned == "true");
    let Extension(engine) = visit.engine();
    let kept = guild_state::runtime(&engine.db, visit.guild_id()).await?;
    let mut pinned = kept.sidebar_favorites.unwrap_or_default();
    let was_pinned = pinned.iter().any(|path| path == page);
    pinned.retain(|path| path != page);
    if wanted.unwrap_or(!was_pinned) {
        pinned.push(page.to_string());
    }
    let body = JsonBody(json!({ "sidebarFavorites": pinned }));
    answer_of_write(save_settings(visit.engine(), visit.member.clone(), body)).await?;
    Ok(wanted.is_some())
}
