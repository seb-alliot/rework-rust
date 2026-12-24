//! The preferences tab: the choices it offers, and where each family of
//! notifications reaches the member. What is picked is known by the browser
//! only, except the language.
use runique::{prelude::*, utils::aliases::ADb};

use crate::{
    entities::notification_preference::{Column, Entity, Model},
    notifications::CATEGORIES,
    pages::dashboard::shared::translated_texts::{Texts, text, texts},
};

/// What the script says, or writes in the page.
const SAID: &[&str] = &[
    "us_autosave",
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
    "us_saved_auto",
    "us_timezone_auto",
    "us_timezone_desc",
];

/// How a theme is called: by a text, or by a name no language changes.
#[derive(Clone, Copy)]
enum Called {
    Text(&'static str),
    Name(&'static str),
}

/// The themes, in the order of the Svelte dashboard.
const THEMES: [(&str, Called); 10] = [
    ("light", Called::Text("thx_light")),
    ("dark", Called::Text("thx_dark")),
    ("midnight", Called::Name("Midnight")),
    ("nord", Called::Name("Nord")),
    ("sunset", Called::Name("Sunset")),
    ("forest", Called::Text("thx_forest")),
    ("amoled", Called::Name("AMOLED")),
    ("lavender", Called::Text("thx_lavender")),
    ("ocean", Called::Text("thx_ocean")),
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

/// Where a family of notifications reaches the member.
#[derive(Serialize)]
pub struct Family {
    category: &'static str,
    label: String,
    icon: &'static str,
    dashboard: bool,
    /// Private messages on Discord.
    dm: bool,
    /// A daily summary instead of the private messages.
    digest: bool,
}

/// A family alone, once it is changed.
#[derive(Serialize)]
pub struct FamilyRow {
    family: Family,
    here: String,
    text: Texts,
}

impl FamilyRow {
    /// `None` for a family that doesn't exist.
    pub async fn read(
        db: &ADb,
        user_id: &str,
        category: &str,
        here: String,
    ) -> Result<Option<Self>, DbErr> {
        let Some(category) = CATEGORIES.into_iter().find(|known| *known == category) else {
            return Ok(None);
        };
        let saved = Entity::find()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::Category.eq(category))
            .one(db)
            .await?;
        Ok(Some(Self {
            family: Family::of(category, saved.as_ref()),
            here,
            text: texts(&["ntf_prefs_dashboard", "ntf_prefs_digest", "ntf_prefs_dm"]),
        }))
    }
}

impl Family {
    /// Without a line, a family reaches the dashboard and the private messages.
    fn of(category: &'static str, saved: Option<&Model>) -> Self {
        Self {
            category,
            label: family_label(category),
            icon: family_icon(category),
            dashboard: saved.is_none_or(|row| row.dashboard),
            dm: saved.is_none_or(|row| row.dm),
            digest: saved.is_some_and(|row| row.digest),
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
    said: Texts,
}

impl Preferences {
    pub async fn read(db: &ADb, user_id: &str) -> Result<Self, DbErr> {
        let saved = Entity::find()
            .filter(Column::UserId.eq(user_id))
            .all(db)
            .await?;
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
            said: texts(SAID),
        })
    }
}

fn family_label(category: &str) -> String {
    text(match category {
        "staff" => "ntf_cat_staff",
        "planning" => "ntf_cat_planning",
        "recruitment" => "ntf_cat_recruitment",
        "moderation" => "ntf_cat_moderation",
        "security" => "ntf_cat_security",
        "tickets" => "ntf_cat_tickets",
        "community" => "ntf_cat_community",
        _ => "ntf_cat_system",
    })
}

fn family_icon(category: &str) -> &'static str {
    match category {
        "staff" => "user-check",
        "planning" => "calendar",
        "recruitment" => "users",
        "moderation" => "shield",
        "security" => "lock",
        "tickets" => "ticket",
        "community" => "sparkles",
        _ => "cpu",
    }
}
