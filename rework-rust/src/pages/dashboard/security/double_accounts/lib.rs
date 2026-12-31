//! `/dashboard/{guild_id}/security/accounts/{tab}`: the members with two
//! accounts, as `DoubleAccounts.svelte`. The links already made, the members
//! the bot suspects, the map of what binds them, the identity check, the
//! settings, and what Discord's own AutoMod stopped. `writes.rs` says what is
//! written from it.
mod detections;
mod groups;
mod links;
mod network;
mod page_content;
mod routes;
mod settings;
mod texts;
mod writes;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use self::detections::Filters;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use page_content::show;
use tools::{
    forms::htmx_forms::{is_from_htmx, leaving_for},
    page::page_links::link_to,
};

pub use self::{
    groups::choose_main_account,
    writes::{
        change_link, decide_detection, deploy_identity, keep_messages, save_identity,
        save_settings, scan_members,
    },
};
pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/security/double_accounts.html";

/// What stands under its header.
const PARTS: &str = "pages/dashboard/security/_double_accounts.html";

const PATH: &str = "/security/accounts";

const MODULE: &str = "double_accounts";

/// The first is at the address of the page itself.
const TABS: [(&str, &str, &str); 6] = [
    ("links", "da_tab_links", "link-2"),
    ("detections", "da_tab_detections", "shield-alert"),
    ("network", "da_tab_network", "git-merge"),
    ("verification", "da_tab_verification", "shield-check"),
    ("config", "da_tab_config", "settings"),
    ("automod", "dam_tab", "shield-alert"),
];

/// One of [`TABS`], by its name.
#[derive(Clone, Copy, PartialEq)]
struct Tab(&'static str);

impl Tab {
    const LINKS: Self = Self("links");

    const CONFIG: Self = Self("config");

    /// Its script only reads the page as it opens.
    const VERIFICATION: Self = Self("verification");

    /// The first one for any other name.
    fn named(name: &str) -> Self {
        let found = TABS.iter().find(|(tab, ..)| *tab == name);
        found.map_or(Self::LINKS, |&(tab, ..)| Self(tab))
    }

    fn address(self, guild_id: &str) -> String {
        let page = link_to(guild_id, PATH);
        if self == Self::LINKS {
            page
        } else {
            format!("{page}/{}", self.0)
        }
    }
}

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

/// `links`: `status`; `detections`: the filters and `report`, the member whose
/// report is open; `automod`: `days`.
#[derive(Deserialize, Default)]
pub struct Asked {
    status: Option<String>,
    #[serde(flatten)]
    filters: Filters,
    report: Option<String>,
    days: Option<String>,
}

impl Asked {
    /// What the tab is filtered by, the report left out, as an address holds it.
    fn query(&self) -> String {
        let status = [("status", &self.status), ("days", &self.days)];
        let pairs = status.into_iter().chain(self.filters.pairs());
        let pairs = pairs.filter_map(|(name, value)| Some((name, value.as_deref()?)));
        let pairs = pairs.filter(|(_, value)| !value.is_empty());
        let pairs =
            pairs.map(|(name, value)| format!("{name}={}", runique::urlencoding::encode(value)));
        pairs.collect::<Vec<_>>().join("&")
    }

    /// `here`, the address of the tab, with its filters.
    fn address(&self, here: &str) -> String {
        match self.query() {
            query if query.is_empty() => here.to_string(),
            query => format!("{here}?{query}"),
        }
    }
}

pub async fn double_accounts(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let tab = Tab::named(&tab.unwrap_or_default());
    if tab == Tab::VERIFICATION && is_from_htmx(&request.headers) {
        return Ok(leaving_for(&request, &tab.address(visit.guild_id())));
    }
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, tab, asked).await
}
