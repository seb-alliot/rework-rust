//! The preferences tab: the choices it offers, and where each family of
//! notifications reaches the member. What is picked is known by the browser
//! only, except the language.
mod families;

use runique::{prelude::*, utils::aliases::ADb};

use base_auth::cookies::cookie_value;
use dashboard_frame::visit::member_visit::Visit;
use entities_settings::notification_preference::Entity;
use families::Family;
use member_notifications::CATEGORIES;
use tools::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

pub use families::FamilyRow;

/// What the script says, or writes in the page.
const SAID: &[&str] = &[
    "us_contrast_accent",
    "us_contrast_panel",
    "us_contrast_secondary",
    "us_contrast_text",
    "us_desktop_notif_desc",
    "us_export_started",
    "us_import_invalid",
    "us_import_success",
    "us_notif_blocked_hint",
    "us_notif_denied",
    "us_notif_preview_body",
    "us_notif_preview_sent",
    "us_notif_unavailable",
    "us_reset_done",
    "us_timezone_auto",
    "us_timezone_desc",
];

/// Written by `/logs/expand`, of the page of the Discord logs.
const LOGS_EXPAND_COOKIE: &str = "kotbo_logs_expand";

/// How a theme is called: by a text, or by a name no language changes.
#[derive(Clone, Copy)]
enum Called {
    Text(&'static str),
    Name(&'static str),
}

/// The themes, in the order of the Svelte dashboard.
const THEMES: [(&str, Called); 12] = [
    ("light", Called::Text("thx_light")),
    ("dark", Called::Text("thx_dark")),
    ("midnight", Called::Name("Midnight")),
    ("nord", Called::Name("Nord")),
    ("sunset", Called::Name("Sunset")),
    ("forest", Called::Text("thx_forest")),
    ("amoled", Called::Name("AMOLED")),
    ("lavender", Called::Text("thx_lavender")),
    ("ocean", Called::Text("thx_ocean")),
    // Shown in winter only: `theme.js` knows when.
    ("christmas", Called::Text("thx_christmas")),
    ("snow", Called::Text("thx_snow")),
    ("custom", Called::Name("Custom")),
];

const ACCENTS: [(&str, &str); 6] = [
    ("violet", "us_color_violet"),
    ("blue", "us_color_blue"),
    ("green", "us_color_green"),
    ("rose", "us_color_rose"),
    ("orange", "us_color_orange"),
    ("cyan", "us_color_cyan"),
];

/// The colors of a custom theme, as the browser keeps them.
const CUSTOM_COLORS: [(&str, &str); 4] = [
    ("background", "us_color_background"),
    ("surface", "us_color_surface"),
    ("text", "us_color_text"),
    ("surfaceContainer", "us_color_panel"),
];

const SECTIONS: [(&str, &str, &str); 6] = [
    ("us-appearance", "us_appearance", "palette"),
    ("us-region", "us_language_region", "globe"),
    ("us-navigation", "us_navigation", "menu"),
    ("us-notifications", "us_notifications", "bell"),
    ("us-privacy", "us_privacy", "shield"),
    ("us-data", "us_data", "download"),
];

const DATE_FORMATS: [(&str, &str, &str); 3] = [
    ("relative", "us_datefmt_relative", "us_datefmt_relative_ex"),
    ("absolute", "us_datefmt_absolute", "us_datefmt_absolute_ex"),
    ("both", "us_datefmt_both", "us_datefmt_both_ex"),
];

const SIDEBAR_BEHAVIORS: [(&str, &str, &str); 3] = [
    ("auto", "us_sidebar_auto", "us_sidebar_auto_desc"),
    ("always-open", "us_sidebar_open", "us_sidebar_open_desc"),
    (
        "always-closed",
        "us_sidebar_closed",
        "us_sidebar_closed_desc",
    ),
];

const SOUNDS: [(&str, &str); 4] = [
    ("INFO", "us_sound_type_info"),
    ("SUCCESS", "us_sound_type_success"),
    ("WARNING", "us_sound_type_warning"),
    ("ERROR", "us_sound_type_error"),
];

/// Something to pick, or a place of the page.
#[derive(Serialize)]
struct Named {
    id: &'static str,
    label: String,
    icon: &'static str,
}

impl Named {
    fn of(id: &'static str, label: &str) -> Self {
        Self {
            id,
            label: text(label),
            icon: "",
        }
    }
}

/// An option of a `segmented`.
#[derive(Serialize)]
struct Pick {
    value: &'static str,
    label: String,
    title: String,
}

/// The options of a `segmented`, and what the row says under each.
#[derive(Serialize)]
struct Explained {
    options: Vec<Pick>,
    /// By value.
    descriptions: Texts,
    /// The one of the first, shown until the script knows which is picked.
    first: String,
}

impl Explained {
    fn of(choices: &[(&'static str, &'static str, &'static str)]) -> Self {
        Self {
            options: choices
                .iter()
                .map(|&(value, label, _)| Pick {
                    value,
                    label: text(label),
                    title: String::new(),
                })
                .collect(),
            descriptions: choices
                .iter()
                .map(|&(value, _, description)| (value, text(description)))
                .collect(),
            first: choices
                .first()
                .map(|&(.., description)| text(description))
                .unwrap_or_default(),
        }
    }
}

/// What `components/user_settings/preferences.html` shows.
#[derive(Serialize)]
pub struct Preferences {
    sections: Vec<Named>,
    themes: Vec<Named>,
    accents: Vec<Named>,
    custom_colors: Vec<Named>,
    languages: Vec<Pick>,
    date_formats: Explained,
    sidebar_behaviors: Explained,
    sounds: Vec<Named>,
    families: Vec<Family>,
    /// Whether this browser always unfolds the logs, and where it says so.
    always_expands_logs: bool,
    logs_expansion: String,
    said: &'static Texts,
}

impl Preferences {
    pub async fn read(db: &ADb, visit: &Visit) -> Result<Self, DbErr> {
        let user_id = visit.member.session.user_id.as_str();
        let saved = search!(Entity => UserId eq user_id).all(db).await?;
        let families = CATEGORIES.map(|category| {
            let saved = saved.iter().find(|row| row.category == category);
            Family::of(category, saved)
        });
        Ok(Self {
            sections: SECTIONS
                .into_iter()
                .map(|(id, label, icon)| Named {
                    id,
                    label: text(label),
                    icon,
                })
                .collect(),
            themes: THEMES
                .into_iter()
                .map(|(id, called)| Named {
                    id,
                    label: match called {
                        Called::Text(name) => text(name),
                        Called::Name(name) => name.to_string(),
                    },
                    icon: "",
                })
                .collect(),
            accents: ACCENTS
                .into_iter()
                .map(|(id, label)| Named::of(id, label))
                .collect(),
            custom_colors: CUSTOM_COLORS
                .into_iter()
                .map(|(id, label)| Named::of(id, label))
                .collect(),
            languages: vec![
                Pick {
                    value: "fr",
                    label: "FR".to_string(),
                    title: text("settings_language_fr"),
                },
                Pick {
                    value: "en",
                    label: "EN".to_string(),
                    title: text("settings_language_en"),
                },
            ],
            date_formats: Explained::of(&DATE_FORMATS),
            sidebar_behaviors: Explained::of(&SIDEBAR_BEHAVIORS),
            sounds: SOUNDS
                .into_iter()
                .map(|(id, label)| Named::of(id, label))
                .collect(),
            families: families.into(),
            always_expands_logs: cookie_value(visit.headers(), LOGS_EXPAND_COOKIE) == Some("1"),
            logs_expansion: link_to(visit.guild_id(), "/logs/expand"),
            said: kept_texts(SAID),
        })
    }
}
