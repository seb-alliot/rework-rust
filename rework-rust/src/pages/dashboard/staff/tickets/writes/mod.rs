//! What is written from the page of the tickets. The bot does what Discord has to hear
//! of; the rest is written here. Each route checks by itself who may write.
mod articles;
mod connections;
mod foreign_tickets;
mod handling;
mod prepared_answers;
mod properties;
mod setup;

use runique::{axum::http::Uri, http::request::Request as Page, prelude::*, success};

use super::{CONTENT, NAME, PATH, Tab, show};
use base_web::response::Failure;
use dashboard_frame::{
    staff::answers::encoded,
    visit::{
        member_visit::{Visit, render_page},
        opened_page::OpenedPage,
    },
};
use tools::{
    forms::htmx_forms::{is_from_htmx, leaving_for, moved_to, refused, with_failure_message},
    page::page_links::query_of,
    writing::translated_texts::text,
};

pub use articles::{copy_article, remove_article, save_article, switch_article};
pub use connections::{connection, remove_connection, save_connection, test_connection};
pub use foreign_tickets::{search_foreign_tickets, take_foreign_tickets};
pub use handling::{act_on_ticket, answer_member, assign, close, reject, transfer, unarchive};
pub use prepared_answers::{copy_macro, remove_macro, save_macro, save_signature, switch_macro};
pub use properties::{change_priority, change_tags, lock, pin, rename, unlock, unpin};
pub use setup::{add_ban, lift_ban, remove_transcript, save_config, send_panel, set_up};

/// The macro that isn't saved yet, in the address.
const NEW: &str = "new";

/// What a write leaves on the page.
#[derive(Default)]
struct Done {
    said: Option<String>,
    /// What the address opened, and no longer does.
    closes: &'static str,
}

impl Done {
    fn quietly() -> Self {
        Self::default()
    }

    fn saying(key: &str) -> Self {
        Self {
            said: Some(text(key)),
            ..Self::default()
        }
    }

    fn closing(self, closes: &'static str) -> Self {
        Self { closes, ..self }
    }
}

/// The page as it is after what was done, or why it wasn't.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    done: Result<Done, Failure>,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    let done = match done {
        Ok(done) => done,
        Err(failure) => return Ok(refused(&request, failure, &opened.address()).await),
    };
    let asked: Vec<(String, String)> = opened.asked();
    let kept: Vec<(&str, &str)> = asked
        .iter()
        .filter(|(name, _)| done.closes.is_empty() || name != done.closes)
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let query = query_of(&kept);
    let opened = opened.asking(query.trim_start_matches('?'));
    let address = opened.address();
    if !is_from_htmx(&request.headers) {
        if let Some(said) = done.said {
            success!(request.notices => said);
        }
        return Ok(leaving_for(&request, &address));
    }
    let tab = Tab::named(&opened.tab).unwrap_or(Tab::Inbox);
    let asked = address.parse::<Uri>().unwrap_or_default();
    let headers = request.headers.clone();
    let shown = show(engine, visit, tab, &asked, &headers, |_, page| {
        let part = moved_to(render_page(request, CONTENT, None, NAME, page), &address);
        match done.said {
            Some(said) => with_failure_message(part, &said),
            None => part,
        }
    });
    let shown = shown.await?;
    Ok(shown.unwrap_or_else(|| StatusCode::NOT_FOUND.into_response()))
}

/// Where the bot takes what is done with the ticket of the address.
fn to_bot(request: &Page, deed: &str) -> String {
    format!("/tickets/{}/{deed}", encoded(request, "ticket_id"))
}

// Who may not open a ticket, and the transcripts.
