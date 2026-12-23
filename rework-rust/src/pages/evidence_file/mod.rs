//! `/sanction-evidence/{file_id}`: a file attached to a sanction report, shown
//! on a page of its own. Its script asks for the signed link: the API tells
//! who may read the file.
mod texts;

use runique::{
    axum::extract::{FromRequest, Request},
    http::request::Request as Page,
    prelude::*,
};

use crate::{
    frontend::{is_preview_crawler, serve_link_preview},
    pages::dashboard::shared::translated_texts::{Texts, texts},
};

const TEMPLATE: &str = "pages/evidence_file.html";

/// What the script says.
const SAID: &[&str] = &[
    "sef_default_name",
    "sef_err_details",
    "sef_err_fetch",
    "sef_err_load",
];

#[derive(Deserialize)]
pub struct InPath {
    file_id: String,
}

/// What `pages/evidence_file.html` shows.
#[derive(Serialize)]
struct EvidencePage {
    file_id: String,
    said: Texts,
    text: Texts,
}

pub async fn evidence_file(Path(InPath { file_id }): Path<InPath>, request: Request) -> Response {
    if is_preview_crawler(request.headers()) {
        return serve_link_preview(request).await;
    }
    // It becomes a part of an address.
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if file_id.is_empty() || !file_id.chars().all(is_plain) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let mut page = match Page::from_request(request, &()).await {
        Ok(page) => page,
        Err(refused) => return refused,
    };
    let shown = EvidencePage {
        file_id,
        said: texts(SAID),
        text: texts(texts::TEXTS),
    };
    page.context.insert("evidence", &shown);
    match page.render(TEMPLATE) {
        Ok(response) => response,
        Err(failure) => failure.into_response(),
    }
}
