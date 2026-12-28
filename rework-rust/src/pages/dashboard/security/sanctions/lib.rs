//! `/dashboard/{guild_id}/security/sanctions/{tab}`, as `security/Sanctions.svelte`:
//! the sanctions given and their reports, the settings and the scales, the
//! appeals of the sanctioned, what Discord's own AutoMod stopped, and, out of
//! the tabs, the permissions waiting for an administrator's approval. `writes.rs`
//! says what is written from the lists, `appeal_writes.rs` from the appeals and
//! the approvals.
mod appeal_writes;
pub mod dossier;
mod evidence;
pub mod labels;
mod page_content;
mod routes;
pub mod rules;
pub mod saved;
mod tab_pages;
mod texts;
mod writes;

pub use routes::routes;
use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

pub use self::{
    appeal_writes::{allow_again, decide_appeal, decide_approval, decide_item},
    evidence::{add_file, find_messages, find_transcripts, remove_file, transcribe_messages},
    writes::{
        change_picked, change_report, create_report, import, remove, restore, save_settings,
        switch_ban_notice, update_report,
    },
};

use crate::tab_pages::history::Asked;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use page_content::show;
use tools::page::page_links::link_to;

const TEMPLATE: &str = "pages/dashboard/security/sanctions.html";
/// All of it but its styles and its scripts: its header changes with the tab.
const PARTS: &str = "pages/dashboard/security/_sanctions.html";
const PATH: &str = "/security/sanctions";
const MODULE: &str = "sanctions";

/// The first is at the address of the page itself; `settings` is for who
/// writes the settings.
const TABS: [(&str, &str, &str); 4] = [
    ("sanctions", "sc_tab_history", "alert-triangle"),
    ("settings", "sc_tab_configuration", "settings"),
    ("appeals", "nav_ban_appeals", "gavel"),
    ("automod", "dam_tab", "shield-alert"),
];

/// Out of the tabs: reached from the filters and the old `/admin-lock`.
const ADMIN_APPROVAL: &str = "admin-approval";

/// The tab `name`, the first one for any other name.
fn tab_named(name: &str) -> &'static str {
    let mut tabs = TABS.iter().map(|(tab, ..)| *tab).chain([ADMIN_APPROVAL]);
    tabs.find(|tab| *tab == name).unwrap_or(TABS[0].0)
}

/// The address of `tab`, without its query.
fn address_of(tab: &str, guild_id: &str) -> String {
    let page = link_to(guild_id, PATH);
    if tab == TABS[0].0 {
        page
    } else {
        format!("{page}/{tab}")
    }
}

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

pub async fn sanctions(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    Query(asked): Query<Vec<(String, String)>>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let tab = tab_named(&tab.unwrap_or_default());
    show(&engine, &visit, request, tab, Asked(asked)).await
}
