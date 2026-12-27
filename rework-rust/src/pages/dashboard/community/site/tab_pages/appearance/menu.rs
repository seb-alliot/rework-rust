//! The menu of the site.
use std::borrow::Cow;

use runique::prelude::Serialize;

use super::look::{Choice, SECTIONS};
use crate::saved::{NavItem, Site, SiteState};
use base_security::crypto::random_text;
use tools::writing::translated_texts::{Texts, text, text_with, texts};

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
pub(super) struct Menu<'a> {
    entries: Vec<Entry<'a>>,
    pages: Vec<PageChoice<'a>>,
    sections: Vec<Choice>,
    most_entries: usize,
    most_under_one: usize,
    longest_label: usize,
    /// Why no entry can be added once the menu is full.
    full: String,
}

#[derive(Serialize)]
struct Entry<'a> {
    /// What its fields are named after.
    key: String,
    /// The key of the one it is under; empty at the top.
    parent: String,
    id: Cow<'a, str>,
    label: &'a str,
    /// `page`, `section`, `url` or `none`.
    kind: &'static str,
    page_id: &'a str,
    /// The page it leads to is gone: kept as it is until the member picks another.
    page_is_gone: bool,
    section: &'a str,
    href: &'a str,
    under: Vec<Entry<'a>>,
}

/// What `pages/dashboard/community/_site_menu_entry.html` shows.
#[derive(Serialize)]
pub struct NewEntry<'a> {
    /// Where the forms go.
    address: String,
    entry: Entry<'a>,
    menu: Menu<'a>,
    pub(super) text: Texts,
}

#[derive(Serialize)]
struct PageChoice<'a> {
    id: &'a str,
    title: &'a str,
}

pub(super) fn menu<'a>(state: &'a SiteState, site: &'a Site) -> Menu<'a> {
    let pages: Vec<PageChoice> = state
        .pages
        .iter()
        .filter(|page| page.kind == "PAGE")
        .map(|page| PageChoice {
            id: &page.id,
            title: &page.title,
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
pub fn new_entry<'a>(
    state: &'a SiteState,
    site: &'a Site,
    parent: &str,
    address: String,
) -> NewEntry<'a> {
    let key = random_text::<6>().map(|letters| format!("nav-{letters}"));
    let key = key.unwrap_or_default();
    NewEntry {
        address,
        entry: Entry {
            id: key.clone().into(),
            key,
            parent: parent.to_string(),
            label: "",
            kind: "section",
            page_id: "",
            page_is_gone: false,
            section: SECTIONS[0].0,
            href: "",
            under: Vec::new(),
        },
        menu: menu(state, site),
        text: texts(ENTRY_TEXTS),
    }
}

fn entry<'a>(
    item: &'a NavItem,
    pages: &[PageChoice<'_>],
    key: String,
    parent: String,
) -> Entry<'a> {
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
                target.page_id.as_str(),
                target.section.as_str(),
                target.href.as_str(),
            )
        })
        .unwrap_or_default();
    Entry {
        id: Cow::Borrowed(&item.id),
        label: &item.label,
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
