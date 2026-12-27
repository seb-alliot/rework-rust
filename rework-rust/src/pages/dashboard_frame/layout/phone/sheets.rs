//! What the bars of a phone open: the menu with its search, the account, the servers,
//! and the choice of the shortcuts. Asked once per page, by a phone only (`phone.js`).
use std::borrow::Cow;

use runique::prelude::*;

use crate::{
    layout::{
        page_frame::{self, Shell},
        page_words::words_of,
        side_menu::MenuPage,
    },
    visit::member_visit::Visit,
};
use base_web::response::Failure;
use guild_custom_domains::owner_visited;
use tools::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const TEMPLATE: &str = "pages/phone_sheets.html";

/// The shortcuts the bar below holds, besides "More".
const SLOTS: &str = "4";

const TEXTS: &[&str] = &[
    "common_cancel",
    "common_change",
    "common_clear",
    "common_close",
    "fiche_resize",
    "mp_module_off_title",
    "nav_account",
    "nav_appearance",
    "nav_browse",
    "nav_favorite",
    "nav_language",
    "nav_more",
    "nav_pinned",
    "nav_preferences",
    "nav_recents",
    "nav_search_pages",
    "nav_search_results",
    "nav_shortcuts",
    "nav_suggestions",
    "nav_switch_server",
    "nav_tabbar_add",
    "nav_tabbar_add_one",
    "nav_tabbar_chosen",
    "nav_tabbar_hint",
    "nav_tabbar_move_left",
    "nav_tabbar_move_right",
    "nav_tabbar_remove",
    "nav_tabbar_reset",
    "nav_tabbar_title",
    "nav_theme",
    "nav_theme_dark_short",
    "nav_theme_light_short",
    "navbar_documentation",
    "navbar_feedback",
    "navbar_lang_switch",
    "navbar_logout",
    "navbar_my_activity",
    "navbar_my_profile",
    "navbar_settings",
    "navbar_support_server",
    "navbar_tutorial",
    "navbar_vote_topgg",
    "sidebar_no_results",
    "wr_nav",
];

#[derive(Deserialize)]
pub struct Asked {
    /// The page shown, as the menu writes its address.
    #[serde(default)]
    page: String,
}

/// What `pages/phone_sheets.html` shows, besides the `Shell`.
#[derive(Serialize)]
struct Sheets<'a> {
    groups: Vec<PageGroup<'a>>,
    activity: String,
    /// A server's own bot leads neither to Kotbo's support nor to its votes.
    is_white_label: bool,
    slots: &'static str,
    slots_text: String,
    full_text: String,
    text: &'static Texts,
}

#[derive(Serialize)]
struct PageGroup<'a> {
    name: Cow<'a, str>,
    /// The one without a name of its own in the menu.
    is_general: bool,
    pages: Vec<SearchedPage<'a>>,
}

#[derive(Serialize)]
struct SearchedPage<'a> {
    page: &'a MenuPage,
    /// What finds it besides its name.
    words: String,
}

impl<'a> Sheets<'a> {
    fn of(shell: &'a Shell, is_white_label: bool) -> Self {
        let count = [("count", SLOTS)];
        let general = text("nav_group_general");
        let groups = shell.menu.groups().into_iter().map(|(name, pages)| {
            let pages = pages.into_iter().map(|page| SearchedPage {
                words: words_of(page.path),
                page,
            });
            PageGroup {
                is_general: name == general,
                name,
                pages: pages.collect(),
            }
        });
        Self {
            groups: groups.collect(),
            activity: link_to(&shell.guild_id, "/activity"),
            is_white_label,
            slots: SLOTS,
            slots_text: text_with("nav_tabbar_subtitle", &count),
            full_text: text_with("nav_tabbar_full", &count),
            text: kept_texts(TEXTS),
        }
    }
}

/// `GET /dashboard/{guild_id}/phone-sheets?page=`.
pub async fn of_server(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let (framed, owner) = tokio::join!(
        page_frame::load(&engine, &visit.member, &asked.page),
        owner_visited(&engine.db, visit.headers()),
    );
    let Some((shell, _)) = framed? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let sheets = Sheets::of(&shell, owner?.is_some());
    Ok(visit.show(TEMPLATE, &shell, "sheets", &sheets).await)
}
