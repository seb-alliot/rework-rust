//! `/dashboard/{guild_id}/site/{tab}`, as `Site.svelte`: the community site of
//! the server. Without a site, it is composed from the server, or made from a
//! template when that fails; with one, five tabs: overview and traffic,
//! content, appearance and menu, growth, settings.
//!
//! The old addresses of the tabs still open: `/site/wiki`, `/site/blog` and
//! `/site/commentaires` the content on that view, `/site/menu` the appearance.
mod opened_tab;
mod page_content;
pub mod page_editor;
pub mod reasons;
mod routes;
pub mod saved;
pub mod tab_pages;
mod texts;
mod themes;
mod wizard;
mod writes;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use base::common::web::response::Failure;
use page_content::show;
use pages_core::dashboard::shared::page::member_visit::Visit;

pub use self::writes::{
    add_category, add_page, add_vote_site, change_agent, change_category, change_comment,
    change_page, change_state, change_template, change_topic, change_vote_site, compose, create,
    delete_image, delete_post, new_menu_entry, order_categories, order_pages, order_vote_sites,
    run_automatic, save_automatic, save_look, save_menu, save_profile, save_settings,
    settle_category, settle_template, settle_vote_site, share_template,
};
pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/community/site.html";

/// What the tabs and the forms change: alone when htmx asks.
const PART: &str = "pages/dashboard/community/_site_content.html";

const PATH: &str = "/site";

const MODULE: &str = "site";

/// The first is at the address of the page itself.
const TABS: [(&str, &str, &str); 5] = [
    ("apercu", "ste_tab_overview", "layout"),
    ("contenu", "ste_tab_content", "file-text"),
    ("apparence", "ste_tab_appearance", "palette"),
    ("croissance", "ste_tab_growth", "trending-up"),
    ("reglages", "ste_tab_settings", "settings"),
];

/// The tabs of before, and the one that holds them now.
const OLD_TABS: [(&str, &str); 8] = [
    ("pages", "contenu"),
    ("wiki", "contenu"),
    ("blog", "contenu"),
    ("commentaires", "contenu"),
    ("menu", "apparence"),
    ("votes", "croissance"),
    ("forum", "croissance"),
    ("frequentation", "apercu"),
];

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    /// The period of the traffic, in days.
    days: Option<String>,
    /// The curve of the traffic: `views` or `visitors`.
    metric: Option<String>,
    /// The pages searched in the content.
    q: Option<String>,
    /// The comments shown: `PENDING`, `VISIBLE` or `HIDDEN`.
    status: Option<String>,
    /// Opens the gallery of templates over the tab; `share` on its form that
    /// shares the site.
    gallery: Option<String>,
    /// The category and the search of the gallery.
    category: Option<String>,
    gq: Option<String>,
    /// The vote site, or the category of the forum, edited in a dialog: `new`
    /// or its id.
    vote: Option<String>,
    forum: Option<String>,
}

impl Asked {
    /// The templates of the gallery.
    fn of_gallery() -> Self {
        Self {
            gallery: Some("1".to_string()),
            ..Self::default()
        }
    }
}

/// The server has no site yet.
#[derive(Clone, Copy, PartialEq)]
enum Making {
    /// Kotbo composes it from the server.
    Composed,
    /// Composing it failed: the member makes it.
    ByHand,
}

pub async fn site(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let in_path = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let segment = in_path.unwrap_or_default();
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, &segment, &asked, Making::Composed).await
}
