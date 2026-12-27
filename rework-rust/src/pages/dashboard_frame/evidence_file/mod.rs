//! `/sanction-evidence/{file_id}`: a file attached to a sanction report, shown
//! on a page of its own. Its script asks for the signed link: the API tells
//! who may read the file.
mod texts;

use runique::{axum::extract::Request, prelude::*};

use crate::rendered;
use frontend::link_preview;
use tools::writing::{kept_texts::kept_texts, translated_texts::Texts};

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
    said: &'static Texts,
    text: &'static Texts,
}

pub async fn evidence_file(Path(InPath { file_id }): Path<InPath>, request: Request) -> Response {
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => request,
    };
    // It becomes a part of an address.
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if file_id.is_empty() || !file_id.chars().all(is_plain) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let shown = EvidencePage {
        file_id,
        said: kept_texts(SAID),
        text: kept_texts(texts::TEXTS),
    };
    rendered(request, TEMPLATE, "evidence", &shown).await
}
