//! The tabs of the filters. Those of the last three are pages of their own.
use crate::dashboard::shared::{
    figures::measures::PageTab, page::page_links::link_to, writing::translated_texts::text,
};

/// The page of the menu that these tabs belong to.
pub const FILTERS: &str = "/security/filters";

/// The first is at the address of the filters themselves.
const TABS: [(&str, &str, &str); 10] = [
    ("", "am_tab_bot_filters", "shield-alert"),
    ("discord", "am_tab_discord_filters", "shield"),
    ("security", "am_tab_security", "lock"),
    ("behavioral", "am_tab_behavioral", "activity"),
    ("servers", "am_tab_servers", "globe"),
    ("emojis", "am_tab_emojis", "smile"),
    ("exceptions", "am_tab_exceptions", "filter"),
    ("simulator", "sim_tab_label", "history"),
    ("nicknames", "nav_nicknames", "user"),
    ("tags", "tam_tab", "tag"),
];

pub fn filter_tabs(guild_id: &str, active: &str) -> Vec<PageTab> {
    TABS.into_iter()
        .map(|(tab, label, icon)| PageTab {
            label: text(label),
            icon,
            href: filter_page(guild_id, tab),
            active: tab == active,
        })
        .collect()
}

pub fn filter_page(guild_id: &str, tab: &str) -> String {
    link_to(guild_id, format!("{FILTERS}/{tab}").trim_end_matches('/'))
}
