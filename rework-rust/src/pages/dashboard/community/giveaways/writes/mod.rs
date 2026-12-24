//! What the page changes. The bot launches, draws and deletes the contests, and saves
//! the settings, which rewrite the announcements already on Discord; the templates and
//! the saved settings are written here.
mod contests;
mod settings;
mod templates;

use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{PATH, show};
use base::common::web::response::Failure;
use pages_core::dashboard::shared::{
    forms::htmx_forms::{is_from_htmx, refused, telling_in_page},
    page::{member_visit::Visit, opened_page::OpenedPage},
    writing::translated_texts::{text, text_with},
};

pub use contests::{change_contest, launch, new_bonus};
pub use settings::{apply_saved, remove_saved, rename_saved, save_settings};
pub use templates::{add_template, change_template, remove_template};

fn has_name(saved: &Value, name: &str) -> bool {
    let saved = saved["name"].as_str().unwrap_or_default();
    saved.trim().to_lowercase() == name.trim().to_lowercase()
}

/// The first name of the text `key` none of `saved` has yet.
fn free_name(key: &str, saved: &[Value]) -> String {
    let mut number = 1;
    loop {
        let name = text_with(key, &[("n", &number.to_string())]);
        if !saved.iter().any(|saved| has_name(saved, &name)) {
            return name;
        }
        number += 1;
    }
}

fn not_saved(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &text(key))
}

/// The tab the form was sent from, which says `said` where its forms speak, and each of
/// `written` in a notification; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Vec<&str>, Failure>,
    said: &str,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    let written = match written {
        Ok(written) => written,
        Err(failure) => return Ok(refused(&request, failure, &opened.address()).await),
    };
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, said).await);
    }
    let page = show(engine, visit, request, &opened.tab).await?;
    let notifications: Vec<_> = written.into_iter().map(text).collect();
    Ok(telling_in_page(page, said, &notifications))
}
