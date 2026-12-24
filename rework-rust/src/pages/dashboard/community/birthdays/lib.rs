//! `/dashboard/{guild_id}/birthdays`: who is celebrated soon, and how the bot
//! does it. Each tab saves its own settings.
mod announcement;
mod bot_answers;
mod overview;
mod page_content;
mod page_texts;
mod routes;
mod writes;

use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use announcement::ExtraMessage;
use base::common::web::response::Failure;
use overview::{Mark, member_marks};
use page_content::show;
use pages_core::dashboard::shared::page::member_visit::Visit;

pub use routes::routes;
pub use writes::{create_role, new_message, post_panel, save, try_announcement};

const TEMPLATE: &str = "pages/dashboard/community/birthdays.html";

/// What the tabs and the forms change: alone when htmx asks.
const PART: &str = "pages/dashboard/community/_birthdays_content.html";

const PATH: &str = "/birthdays";

const MODULE: &str = "birthdays";

const DAYS_AHEAD: &str = "30";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Overview,
    Announcement,
    Rewards,
    Members,
}

impl Tab {
    const ALL: [(Self, &'static str, &'static str, &'static str); 4] = [
        (Self::Overview, "", "bdy_tab_overview", "gift"),
        (
            Self::Announcement,
            "announcement",
            "bdy_tab_announcement",
            "megaphone",
        ),
        (Self::Rewards, "rewards", "bdy_tab_rewards", "award"),
        (Self::Members, "members", "bdy_tab_members", "calendar"),
    ];

    fn named(name: &str) -> Option<Self> {
        let known = Self::ALL.into_iter().find(|(_, each, ..)| *each == name);
        known.map(|(tab, ..)| tab)
    }

    fn path(self) -> String {
        let (_, name, ..) = Self::ALL[self as usize];
        if name.is_empty() {
            PATH.to_string()
        } else {
            format!("{PATH}/{name}")
        }
    }
}

#[derive(Deserialize)]
pub struct Asked {
    tab: Option<String>,
}

pub async fn birthdays(
    Extension(engine): Extension<AEngine>,
    asked: Result<Path<Asked>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = asked.ok().and_then(|Path(Asked { tab })| tab);
    show(&engine, &visit, request, &asked.unwrap_or_default()).await
}
