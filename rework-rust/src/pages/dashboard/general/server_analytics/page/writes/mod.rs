//! What the page changes: its saved views, the notes on the curves, the alerts and the
//! scheduled reports, the emojis refused and the settings of the silent members. The bot
//! turns on the statistics of the words, counts the members again, sends a report as a
//! test and kicks the silent ones.
mod alerts_and_reports;
mod emojis_and_words;
mod silent_members;
mod views_and_notes;

use runique::{http::request::Request as Page, prelude::*};

use super::show;
use base_web::response::Failure;
use dashboard_frame::visit::{member_visit::Visit, opened_page::OpenedPage};
use guild_core::access::Own;
use server_analytics_frame::PATH;
use tools::{
    forms::htmx_forms::{
        is_from_htmx, refused, saying_failed, saying_partly, with_failure_message,
    },
    writing::translated_texts::text,
};

pub use alerts_and_reports::{act_on_alert, act_on_report, save_alert, save_report};
pub use emojis_and_words::{allow_emoji, ban_emoji, count_members_again, enable_words};
pub use silent_members::{
    preview_cleanup, recompute_silent_members, remove_silent_members, save_silent_members,
};
pub use views_and_notes::{add_note, delete_note, delete_view, save_view};

/// What the address calls a rule or a report that isn't written yet.
const NEW: &str = "new";

/// What to say of a change, and how it went.
enum Said {
    Done(String),
    Partly(String),
    Failed(String),
    /// The page shows it.
    Nothing,
}

impl Said {
    fn done(key: &str) -> Self {
        Self::Done(text(key))
    }
}

/// `{id}`, or another part of the address.
fn named<'a>(request: &'a Page, name: &str) -> &'a str {
    request.get_path(name).unwrap_or_default()
}

fn own_address(visit: &Visit) -> Own {
    Own(visit.member.clone())
}

/// The view it was asked from once written, which says it; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Said, Failure>,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    let said = match written {
        Ok(said) => said,
        Err(failure) => return Ok(refused(&request, failure, &opened.address()).await),
    };
    if !is_from_htmx(&request.headers) {
        let said = match &said {
            Said::Done(said) | Said::Partly(said) | Said::Failed(said) => said,
            Said::Nothing => "",
        };
        return Ok(opened.again(&request, said).await);
    }
    let page = show(engine, visit, request, &opened.tab, &opened.address()).await?;
    Ok(match said {
        Said::Done(said) => with_failure_message(page, &said),
        Said::Partly(said) => saying_partly(page, &said),
        Said::Failed(said) => saying_failed(page, &said),
        Said::Nothing => page,
    })
}
