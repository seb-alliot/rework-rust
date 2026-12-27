//! The file the page is drawn again from.
use runique::{axum::http::Uri, http::request::Request as Page, prelude::*};

use crate::member_case::{Asked, PATH, Tab, show};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::visit::member_visit::Visit;
use tools::{answers::route_answers::query_in, page::page_links::link_to};

/// The id of what is drawn again: `_member_case_content.html`.
pub(super) const ROOT: &str = "member-case";

/// The file a write comes from, and the tab it was open at.
pub(super) struct Place {
    pub(super) id: String,
    /// `/dashboard/{guild_id}/members/{user_id}/case`
    here: String,
    pub(super) tab: Option<String>,
    /// What the tab was asked, without its `?`.
    pub(super) query: String,
}

pub(super) enum Said {
    /// The page shows it.
    Nothing,
    Done(String),
    Partly(String),
}

impl Place {
    /// `None` when the address names nobody.
    pub(super) fn of(visit: &Visit, request: &Page) -> Option<Self> {
        let id = request.get_path("user_id").filter(|id| is_discord_id(id))?;
        let here = link_to(visit.guild_id(), &format!("{PATH}/{id}/case"));
        // The filters change the address, not the forms around them.
        let opened = opened_address(request);
        let tab = opened
            .as_ref()
            .and_then(|address| address.path().strip_prefix(&here))
            .and_then(|rest| rest.strip_prefix('/'));
        Some(Self {
            id: id.to_string(),
            tab: tab.filter(|tab| !tab.is_empty()).map(str::to_string),
            query: tab
                .and(opened.as_ref())
                .and_then(Uri::query)
                .unwrap_or_default()
                .to_string(),
            here,
        })
    }

    pub(super) fn address(&self) -> String {
        let mut address = self.here.clone();
        if let Some(tab) = &self.tab {
            address.push('/');
            address.push_str(tab);
        }
        if !self.query.is_empty() {
            address.push('?');
            address.push_str(&self.query);
        }
        address
    }
}

/// htmx says the address the browser shows, the browser the one of the page.
fn opened_address(request: &Page) -> Option<Uri> {
    ["hx-current-url", "referer"].iter().find_map(|name| {
        let address = request.headers.get(*name)?.to_str().ok()?;
        address.parse::<Uri>().ok()
    })
}

/// The file of a member a form of another page was sent from, as those of the staff.
pub struct OpenedCase {
    pub(super) id: String,
    pub(super) tab: Option<String>,
    pub(super) query: String,
    address: String,
}

impl OpenedCase {
    /// `None` when it was sent from elsewhere.
    pub fn of(visit: &Visit, request: &Page) -> Option<Self> {
        let opened = opened_address(request)?;
        let members = format!("{}/", link_to(visit.guild_id(), PATH));
        let mut rest = opened.path().strip_prefix(&members)?.split('/');
        let id = rest.next().filter(|id| is_discord_id(id))?;
        if rest.next() != Some("case") {
            return None;
        }
        Some(Self {
            id: id.to_string(),
            tab: rest.next().map(str::to_string),
            query: opened.query().unwrap_or_default().to_string(),
            address: opened
                .path_and_query()
                .map(ToString::to_string)
                .unwrap_or_default(),
        })
    }

    pub fn address(&self) -> String {
        self.address.clone()
    }

    /// Whether the tab of the staff is open.
    pub fn is_staff(&self) -> bool {
        self.tab.as_deref() == Some(Tab::Staff.id())
    }

    /// The file as it is now.
    pub async fn drawn(
        self,
        engine: &AEngine,
        visit: &Visit,
        request: Page,
    ) -> Result<Response, Failure> {
        let Query(asked) = query_in::<Asked>(&format!("/?{}", self.query))?;
        show(engine, visit, request, self.id, self.tab, asked).await
    }
}

pub(super) fn unknown() -> Response {
    StatusCode::NOT_FOUND.into_response()
}
