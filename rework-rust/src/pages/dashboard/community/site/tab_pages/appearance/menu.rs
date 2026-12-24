//! The menu of the site.
use runique::prelude::Serialize;

use super::look::{Choice, SECTIONS};
use crate::saved::{NavItem, Site, SiteState};
use base::common::security::crypto::random_text;
use pages_core::dashboard::shared::writing::translated_texts::{Texts, text, text_with, texts};

/// The bot's `SITE_NAV_LIMITS`.
const MOST_ENTRIES: usize = 12;

const MOST_UNDER_ONE: usize = 12;

const LONGEST_LABEL: usize = 40;

/// What an entry added to the menu says.
const ENTRY_TEXTS: &[&str] = &[
    "common_delete",
    "ste_move_down",
    "ste_move_up",
    "ste_nav_add_child",
    "ste_nav_dropdown_hint",
    "ste_nav_label",
    "ste_nav_target",
    "ste_nav_target_none",
    "ste_nav_target_page",
    "ste_nav_target_section",
    "ste_nav_target_url",
];

#[derive(Serialize)]
pub(super) struct Menu {
    entries: Vec<Entry>,
    pages: Vec<PageChoice>,
    sections: Vec<Choice>,
    most_entries: usize,
    most_under_one: usize,
    longest_label: usize,
    /// Why no entry can be added once the menu is full.
    full: String,
}

#[derive(Serialize)]
struct Entry {
    /// What its fields are named after.
    key: String,
    /// The key of the one it is under; empty at the top.
    parent: String,
    id: String,
    label: String,
    /// `page`, `section`, `url` or `none`.
    kind: &'static str,
    page_id: String,
    /// The page it leads to is gone: kept as it is until the member picks another.
    page_is_gone: bool,
    section: String,
    href: String,
    under: Vec<Entry>,
}

/// What `pages/dashboard/community/_site_menu_entry.html` shows.
#[derive(Serialize)]
pub struct NewEntry {
    /// Where the forms go.
    address: String,
    entry: Entry,
    menu: Menu,
    pub(super) text: Texts,
}

#[derive(Serialize)]
struct PageChoice {
    id: String,
    title: String,
}

pub(super) fn menu(state: &SiteState, site: &Site) -> Menu {
    let pages: Vec<PageChoice> = state
        .pages
        .iter()
        .filter(|page| page.kind == "PAGE")
        .map(|page| PageChoice {
            id: page.id.clone(),
            title: page.title.clone(),
        })
        .collect();
    let entries = site
        .navigation
        .iter()
        .enumerate()
        .map(|(index, item)| entry(item, &pages, index.to_string(), String::new()))
        .collect();
    Menu {
        entries,
        pages,
        sections: SECTIONS
            .iter()
            .map(|(value, label)| Choice {
                value,
                label: text(label),
            })
            .collect(),
        most_entries: MOST_ENTRIES,
        most_under_one: MOST_UNDER_ONE,
        longest_label: LONGEST_LABEL,
        full: text_with(
            "ste_nav_reason_limit",
            &[("max", &MOST_ENTRIES.to_string())],
        ),
    }
}

/// An entry the member adds under the entry `parent`, at the top when it is empty.
pub fn new_entry(state: &SiteState, site: &Site, parent: &str, address: String) -> NewEntry {
    let key = random_text::<6>().map(|letters| format!("nav-{letters}"));
    let key = key.unwrap_or_default();
    NewEntry {
        address,
        entry: Entry {
            id: key.clone(),
            key,
            parent: parent.to_string(),
            label: String::new(),
            kind: "section",
            page_id: String::new(),
            page_is_gone: false,
            section: SECTIONS[0].0.to_string(),
            href: String::new(),
            under: Vec::new(),
        },
        menu: menu(state, site),
        text: texts(ENTRY_TEXTS),
    }
}

fn entry(item: &NavItem, pages: &[PageChoice], key: String, parent: String) -> Entry {
    let target = item.target.as_ref();
    let kind = match target.map(|target| target.kind.as_str()) {
        Some("page") => "page",
        Some("section") => "section",
        Some("url") => "url",
        _ => "none",
    };
    let (page_id, section, href) = target
        .map(|target| {
            (
                target.page_id.clone(),
                target.section.clone(),
                target.href.clone(),
            )
        })
        .unwrap_or_default();
    Entry {
        id: item.id.clone(),
        label: item.label.clone(),
        kind,
        page_is_gone: kind == "page" && !pages.iter().any(|page| page.id == page_id),
        page_id,
        section,
        href,
        under: item
            .children
            .iter()
            .enumerate()
            .map(|(index, under)| entry(under, pages, format!("{key}-{index}"), key.clone()))
            .collect(),
        key,
        parent,
    }
}
