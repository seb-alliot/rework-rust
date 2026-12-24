//! The shortcuts to the modules that are on.
use runique::prelude::*;

use crate::cards::{Card, CardLink, Said, Stat};
use pages_core::dashboard::{
    layout::page_frame::Overview,
    shared::writing::translated_texts::{counted, text},
};

/// The pages « Raccourcis » leads to: their text, their icon and its tone.
pub(super) const SHORTCUTS: [(&str, &str, &str, &str); 5] = [
    ("home_absence", "calendar-plus", "primary", "/planning"),
    ("home_meeting", "video", "primary", "/planning"),
    ("nav_modules", "plus-circle", "primary", "/modules"),
    (
        "home_shortcut_stats",
        "bar-chart-2",
        "warning",
        "/analytics",
    ),
    ("home_staff_title", "users", "success", "/staff-management"),
];

#[derive(Serialize)]
pub(super) struct Shortcut {
    pub(super) label: String,
    pub(super) icon: &'static str,
    pub(super) tone: &'static str,
    pub(super) href: String,
}

/// How many modules are on.
pub(super) fn running_modules(state: &Overview, guild_id: &str) -> Card {
    let on = state.modules.iter().filter(|module| module.is_on()).count();
    Card {
        icon: "grid",
        link: CardLink::to(guild_id, "/modules", "home_manage"),
        figures: vec![Stat {
            value: on.to_string(),
            label: counted(
                on as i64,
                "home_modules_active_one",
                "home_modules_active_other",
            ),
            ..Stat::default()
        }],
        notes: vec![Said::new(text("home_modules_none_failing"), "")],
        ..Card::default()
    }
}
