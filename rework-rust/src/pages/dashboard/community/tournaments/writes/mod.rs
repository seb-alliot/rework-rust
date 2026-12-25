//! What the page changes. The bot works out the boards and its messages on Discord;
//! only a tournament nobody sees yet is created and removed here.
mod entrants;
mod results;
mod tournaments;

use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{Asked, PATH, Tab, is_id, show};
use base::common::web::response::Failure;
use dashboard_frame::visit::{member_visit::Visit, opened_page::OpenedPage};
use tools::{
    forms::htmx_forms::{is_from_htmx, moved_to, refused, with_failure_message},
    page::page_links::link_to,
    writing::translated_texts::text,
};

pub use entrants::{
    add_entrant, add_player, admit, change_entrant, order_entrants, paste_entrants, remove_player,
    settle_entrant,
};
pub use results::{enter_result, schedule, undo};
pub use tournaments::{add, change, copy, lay_out, reset_layout, save, start};

/// Where the bot takes what changes a tournament.
fn tournament_path(id: &str) -> String {
    format!("{PATH}/{id}")
}

fn id_in(request: &Page) -> Result<String, Failure> {
    let id = request.get_path("tournament_id").filter(|id| is_id(id));
    id.map(str::to_string).ok_or_else(not_found)
}

fn named(request: &Page, name: &str) -> String {
    urlencoding::encode(request.get_path(name).unwrap_or_default()).into_owned()
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &text("save_failed"))
}

fn unreadable() -> Failure {
    Failure::refused(StatusCode::BAD_GATEWAY, &text("sea_load_error"))
}

impl Asked {
    /// The sheet of a tournament, on its first tab.
    fn sheet(id: String) -> Self {
        Self {
            t: Some(id),
            ..Self::default()
        }
    }

    /// Where the page is, without its dialogs.
    fn address(&self, guild_id: &str) -> String {
        let mut address = link_to(guild_id, PATH);
        if let Some(id) = &self.t {
            address.push_str(&format!("?t={}", urlencoding::encode(id)));
            if self.tab != Tab::Board {
                address.push_str(&format!("&tab={}", self.tab.id()));
            }
            if self.phase > 0 {
                address.push_str(&format!("&phase={}", self.phase));
            }
        }
        address
    }
}

/// The same tab, its dialog closed.
async fn answer_here(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Failure>,
    said: &str,
) -> Result<Response, Failure> {
    let opened = Asked {
        played: None,
        layout: None,
        ..OpenedPage::of(visit, &request, PATH).asked()
    };
    answer(engine, visit, request, written, said, opened).await
}

/// The page as `opened` asks it, which says `said`; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Failure>,
    said: &str,
    opened: Asked,
) -> Result<Response, Failure> {
    if let Err(failure) = written {
        let back = OpenedPage::of(visit, &request, PATH).address();
        return Ok(refused(&request, failure, &back).await);
    }
    let said = text(said);
    let address = opened.address(visit.guild_id());
    if !is_from_htmx(&request.headers) {
        success!(request.notices => said.as_str());
        return Ok(Redirect::to(&address).into_response());
    }
    let page = show(engine, visit, request, opened).await?;
    Ok(moved_to(with_failure_message(page, &said), &address))
}
