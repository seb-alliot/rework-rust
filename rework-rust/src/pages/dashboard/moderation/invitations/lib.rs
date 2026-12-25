//! `/dashboard/{guild_id}/invitations/{tab}`, as `Invitations.svelte`: the
//! invitation links and what they brought, their provenances, the best
//! inviters and the suspended ones; the sheet of one link, as
//! `InviteDetailsModal.svelte`, opened by `?invite=` or at the old address
//! `/invitations/{code}`.
mod list;
mod page_content;
mod routes;
mod saved;
mod sheet;
mod texts;
mod writes;

use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use base::common::web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use guild_members::invites::invitations;
use page_content::show;
use tools::page::page_links::link_to;

pub use self::writes::{change_inviter, change_link, suspend_inviter};
pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/moderation/invitations.html";

/// What its tabs, its filters and its buttons change, for htmx.
const PART: &str = "pages/dashboard/moderation/_invitations_content.html";

const PATH: &str = "/invitations";

const MODULE: &str = "members";

const FIRST_TAB: &str = "invites";

const TABS: [(&str, &str, &str); 4] = [
    (FIRST_TAB, "iv_tab_invites", "mail-open"),
    ("sources", "iv_tab_sources", "tags"),
    ("top", "iv_tab_top", "crown"),
    ("suspensions", "iv_tab_suspensions", "user-x"),
];

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

/// The query of the address, as it came.
pub struct Asked(Vec<(String, String)>);

impl Asked {
    pub fn one(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty())
    }

    /// The same address, `changes` set, or taken out when `None`.
    pub fn with(&self, here: &str, changes: &[(&str, Option<&str>)]) -> String {
        let kept = self
            .0
            .iter()
            .filter(|(name, _)| !changes.iter().any(|(key, _)| key == name))
            .cloned();
        let set = changes
            .iter()
            .filter_map(|(key, value)| Some(((*key).to_string(), (*value)?.to_string())));
        address(here, kept.chain(set))
    }

    /// The pairs of the address but `keys`.
    pub fn kept(&self, keys: &[&str]) -> Vec<(String, String)> {
        self.0
            .iter()
            .filter(|(name, _)| !keys.contains(&name.as_str()))
            .cloned()
            .collect()
    }

    /// What a button of the tab `tab` adds to its address: the page then comes
    /// back as it is.
    fn sent_from(&self, tab: &str) -> String {
        let tab = ("tab".to_string(), tab.to_string());
        address("", std::iter::once(tab).chain(self.0.iter().cloned()))
    }

    /// The same address without `keys`.
    pub fn without(&self, here: &str, keys: &[&str]) -> String {
        address(
            here,
            self.0
                .iter()
                .filter(|(name, _)| !keys.contains(&name.as_str()))
                .cloned(),
        )
    }
}

fn address(here: &str, pairs: impl Iterator<Item = (String, String)>) -> String {
    let query: Vec<String> = pairs
        .map(|(key, value)| format!("{key}={}", urlencoding::encode(&value)))
        .collect();
    if query.is_empty() {
        here.to_string()
    } else {
        format!("{here}?{}", query.join("&"))
    }
}

pub async fn invitations(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    Query(asked): Query<Vec<(String, String)>>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let mut asked = Asked(asked);
    let in_path = in_path
        .ok()
        .and_then(|Path(InPath { tab })| tab)
        .unwrap_or_default();
    // `/invitations/{code}`, the old address of a sheet: the links, the sheet open.
    let is_code = !in_path.is_empty() && !TABS.iter().any(|(tab, ..)| *tab == in_path);
    if is_code && asked.one("invite").is_none() {
        asked.0.push(("invite".to_string(), in_path.clone()));
    }
    show(&engine, &visit, request, &in_path, asked, None).await
}

/// Where the tab `tab` is; the first is at the address of the page itself.
fn address_of(guild_id: &str, tab: &str) -> String {
    let page = link_to(guild_id, PATH);
    if tab == FIRST_TAB {
        page
    } else {
        format!("{page}/{tab}")
    }
}

/// The tab named `asked`, or the first.
fn tab_named(asked: &str) -> &'static str {
    TABS.iter()
        .map(|(tab, ..)| *tab)
        .find(|tab| *tab == asked)
        .unwrap_or(FIRST_TAB)
}

/// As the bot checks it: 2 to 20 letters, digits, `_` and `-`.
fn is_invite_code(code: &str) -> bool {
    (2..=20).contains(&code.len())
        && code
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_')
}
