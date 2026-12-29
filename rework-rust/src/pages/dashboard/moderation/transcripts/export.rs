//! The file of a transcript, which the bot writes.
use runique::{http::request::Request as Page, prelude::*};

use super::{bot_answers::Detail, desk::asked_transcript, viewer::path_of};
use base_bot::relay::forward_to_bot;
use dashboard_frame::visit::member_visit::Visit;
use runique::urlencoding::encode;

const LONGEST_NAME: usize = 60;

/// `GET /logs/transcripts/{transcript_id}/export?format=json`, or `html`. The file is
/// named after the transcript.
pub async fn export(visit: Visit, request: Page) -> Response {
    let Some(id) = asked_transcript(&request) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let format = match request.get_query("format") {
        Some("html") => "html",
        _ => "json",
    };
    let path = path_of(&id);
    let asked = visit.request_to(&format!("{path}/export?format={format}"));
    let (mut file, detail) = tokio::join!(
        forward_to_bot(asked),
        visit.ask_bot_to_work::<Detail>(&path),
    );
    if !file.status().is_success() {
        return file;
    }
    let title = detail.and_then(|detail| detail.meta.title);
    let title = title.filter(|title| !title.is_empty()).unwrap_or(id);
    let name = encode(&format!("{}.{format}", file_name(&title))).into_owned();
    if let Ok(named) = HeaderValue::from_str(&format!("attachment; filename*=UTF-8''{name}")) {
        file.headers_mut().insert("content-disposition", named);
    }
    file
}

/// `title` with a dash for all that isn't a letter, a digit, `_` or `-`.
fn file_name(title: &str) -> String {
    let mut name = String::new();
    let mut is_replaced = false;
    for letter in title.chars() {
        let is_kept = letter.is_alphanumeric() || matches!(letter, '_' | '-');
        if is_kept {
            name.push(letter);
        } else if !is_replaced {
            name.push('-');
        }
        is_replaced = !is_kept;
    }
    name.chars().take(LONGEST_NAME).collect()
}
