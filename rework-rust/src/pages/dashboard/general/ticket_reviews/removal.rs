//! A review taken away: by who manages the server, or asked of them by the staff. The bot
//! does both, as Discord shows the reviews too.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Map, *},
    success,
};

use super::PATH;
use base_web::response::Failure;
use dashboard_frame::{
    staff::answers::{by_bot, encoded},
    visit::{
        member_visit::{OwnVisit, Visit},
        opened_page::OpenedPage,
    },
};
use tools::{
    forms::htmx_forms::{check_action, refused, with_failure_message},
    writing::translated_texts::text,
};

/// `POST /ticket-reviews/{review_id}/delete`: the page opens again without it, its
/// figures counted again.
pub async fn delete_review(visit: Visit, request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = format!("/satisfaction/{}", encoded(&request, "review_id"));
    if let Err(failure) = by_bot(&visit, Method::DELETE, &path, Map::new()).await {
        return Ok(refused_from(&visit, &request, failure).await);
    }
    success!(request.notices => text("tks2_review_deleted"));
    let mut response = StatusCode::NO_CONTENT.into_response();
    let headers = response.headers_mut();
    headers.insert("hx-refresh", HeaderValue::from_static("true"));
    Ok(response)
}

/// `POST /ticket-reviews/{review_id}/ask-deletion`: the bot checks who sees the reviews.
pub async fn ask_deletion(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let review = encoded(&request, "review_id");
    let path = format!("/satisfaction/{review}/delete-request");
    if let Err(failure) = by_bot(&visit, Method::POST, &path, Map::new()).await {
        return Ok(refused_from(&visit, &request, failure).await);
    }
    let said = text("tks2_review_request_sent");
    Ok(with_failure_message(
        StatusCode::NO_CONTENT.into_response(),
        &said,
    ))
}

async fn refused_from(visit: &Visit, request: &Page, failure: Failure) -> Response {
    let address = OpenedPage::of(visit, request, PATH).address();
    refused(request, failure, &address).await
}
