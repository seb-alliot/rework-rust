//! The tabs of the page, each with its address.

use super::PATH;
use tools::{
    figures::measures::CountedTab, page::page_links::link_to, writing::translated_texts::text,
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Tab {
    Inbox,
    Performance,
    Transcripts,
    Satisfaction,
    Macros,
    Blacklist,
    Settings,
}

impl Tab {
    const ALL: [(Self, &'static str, &'static str, &'static str); 7] = [
        (Self::Inbox, "", "e1_tickets_tab_tickets", "message-square"),
        (
            Self::Performance,
            "performance",
            "th_tab_performance",
            "trending-up",
        ),
        (
            Self::Transcripts,
            "transcripts",
            "e1_tickets_tab_transcripts",
            "file-text",
        ),
        (
            Self::Satisfaction,
            "satisfaction",
            "e1_tickets_tab_satisfaction",
            "star",
        ),
        (
            Self::Macros,
            "macros",
            "e1_tickets_tab_macros",
            "message-circle",
        ),
        (
            Self::Blacklist,
            "blacklist",
            "e1_tickets_tab_blacklist",
            "user-x",
        ),
        (
            Self::Settings,
            "config",
            "e1_tickets_tab_config",
            "settings",
        ),
    ];

    /// What follows the page in the address; empty for the first.
    pub(super) fn name(self) -> &'static str {
        let own = Self::ALL.into_iter().find(|(each, ..)| *each == self);
        own.map_or("", |(_, name, ..)| name)
    }

    pub(super) fn named(name: &str) -> Option<Self> {
        let mut tabs = Self::ALL.into_iter();
        let named = tabs.find(|(_, each, ..)| *each == name)?;
        Some(named.0)
    }
}

/// The tabs, `tab` being shown.
pub(super) fn tabs(guild_id: &str, tab: Tab) -> Vec<CountedTab> {
    Tab::ALL
        .into_iter()
        .map(|(each, name, label, icon)| CountedTab {
            label: text(label),
            icon,
            href: link_to(guild_id, format!("{PATH}/{name}").trim_end_matches('/')),
            active: each == tab,
            count: None,
        })
        .collect()
}
