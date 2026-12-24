//! The content of the site, as `SitePagesList.svelte` and `SiteComments.svelte`:
//! the free pages in the order of the menu, the wiki as a tree, the blog by
//! date, and the comments the moderation held back.
mod comments;
mod page_list;

use chrono_tz::Tz;
use runique::prelude::Serialize;

use crate::saved::{Rights, SiteState};
use comments::Comments;
use page_list::{PageList, page_list};
use pages_core::dashboard::shared::page::filter_links::FilterLink;
use pages_core::dashboard::shared::{page::page_links::link_to, writing::translated_texts::text};

pub use comments::{COMMENT_STATUSES, comments};

/// The views of the tab: the segment of their address, what the bot calls
/// their pages, their label.
const VIEWS: [(&str, &str, &str); 4] = [
    ("pages", "PAGE", "ste_tab_pages"),
    ("wiki", "WIKI", "ste_tab_wiki"),
    ("blog", "BLOG", "ste_tab_blog"),
    ("commentaires", "", "ste_tab_comments"),
];

#[derive(Serialize)]
pub struct Content {
    /// The views the member can open; shown when there are several.
    views: Vec<FilterLink>,
    pages: Option<PageList>,
    pub comments: Option<Comments>,
}

/// What the address asks of the tab.
pub struct Asked<'a> {
    pub search: &'a str,
    pub guild_id: &'a str,
    pub zone: &'a Tz,
}

/// The view the member opens: the one of the address when they may, else the
/// first they may open.
pub fn view_of(segment: &str, state: &SiteState) -> Option<&'static str> {
    let open: Vec<&str> = VIEWS
        .iter()
        .map(|(view, ..)| *view)
        .filter(|view| is_open(view, state))
        .collect();
    let wanted = VIEWS
        .iter()
        .map(|(view, ..)| *view)
        .find(|view| *view == segment)
        .unwrap_or(VIEWS[0].0);
    open.iter()
        .find(|view| **view == wanted)
        .or(open.first())
        .copied()
}

fn is_open(view: &str, state: &SiteState) -> bool {
    let Rights {
        manage,
        wiki,
        blog,
        moderate_comments,
        ..
    } = state.rights;
    match view {
        "wiki" => wiki && state.modules.site_wiki,
        "blog" => blog && state.modules.site_blog,
        "commentaires" => moderate_comments && state.modules.site_blog,
        _ => manage,
    }
}

/// The tab on `view`; its comments are added by `comments`.
pub fn content(state: &SiteState, view: &str, asked: &Asked) -> Content {
    let page_address = link_to(asked.guild_id, "/site");
    let views: Vec<FilterLink> = VIEWS
        .iter()
        .filter(|(each, ..)| is_open(each, state))
        .map(|(each, _, label)| FilterLink {
            label: text(label),
            href: address_of(&page_address, each),
            active: *each == view,
        })
        .collect();
    let kind = VIEWS
        .iter()
        .find(|(each, kind, _)| *each == view && !kind.is_empty())
        .map(|(_, kind, _)| *kind);
    Content {
        views,
        pages: kind.map(|kind| page_list(state, kind, &address_of(&page_address, view), asked)),
        comments: None,
    }
}

/// The free pages are at the address of the tab; the other views at their own.
fn address_of(page_address: &str, view: &str) -> String {
    if view == VIEWS[0].0 {
        format!("{page_address}/contenu")
    } else {
        format!("{page_address}/{view}")
    }
}
