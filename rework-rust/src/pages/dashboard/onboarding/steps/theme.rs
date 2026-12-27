//! What the server is for: it decides which channels are laid out and which modules
//! are turned on.
use runique::prelude::*;

use crate::screen_frame::Frame;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use tools::writing::{
    kept_texts::kept_texts,
    translated_texts::{Texts, text},
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/theme.html";

const TEXTS: &[&str] = &[
    "obx_continue",
    "obx_th_already",
    "obx_th_already_count",
    "obx_th_lead_existing",
    "obx_th_lead_new",
    "obx_th_loading",
    "obx_th_title",
    "obx_th_tree_existing",
    "obx_th_tree_new",
];

/// The key, the texts and the icon of each (`theme_list.rs`).
pub(super) const THEMES: [(&str, &str, &str, &str); 4] = [
    (
        "communaute",
        "obp_th_community",
        "obp_th_community_pitch",
        "users",
    ),
    ("gaming", "obp_th_gaming", "obp_th_gaming_pitch", "trophy"),
    (
        "entraide",
        "obp_th_help",
        "obp_th_help_pitch",
        "help-circle",
    ),
    (
        "creation",
        "obp_th_creative",
        "obp_th_creative_pitch",
        "sparkles",
    ),
];

#[derive(Serialize)]
struct ThemeScreen {
    frame: Frame,
    themes: Vec<ThemeCard>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct ThemeCard {
    key: &'static str,
    label: String,
    pitch: String,
    icon: &'static str,
}

pub async fn show_theme(visit: Visit) -> Result<Response, Failure> {
    let screen = ThemeScreen {
        frame: Frame::of("theme"),
        themes: THEMES
            .into_iter()
            .map(|(key, label, pitch, icon)| ThemeCard {
                key,
                label: text(label),
                pitch: text(pitch),
                icon,
            })
            .collect(),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}
