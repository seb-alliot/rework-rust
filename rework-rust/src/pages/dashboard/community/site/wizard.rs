//! The first steps of a site.
use runique::prelude::*;

use crate::saved::SiteState;
use pages_core::dashboard::shared::writing::translated_texts::text;

/// A kind of community and the theme its site starts with, as the bot's
/// `siteTemplates.ts`: key, label, description, icon, accent of the theme.
const KINDS: [(&str, &str, &str, &str, &str); 6] = [
    (
        "general",
        "ste_tpl_general",
        "ste_tpl_general_desc",
        "message-circle",
        "#2f7de1",
    ),
    (
        "gaming",
        "ste_tpl_gaming",
        "ste_tpl_gaming_desc",
        "gamepad-2",
        "#f97316",
    ),
    ("rp", "ste_tpl_rp", "ste_tpl_rp_desc", "castle", "#c9973f"),
    (
        "esport",
        "ste_tpl_esport",
        "ste_tpl_esport_desc",
        "trophy",
        "#e5383b",
    ),
    (
        "etude",
        "ste_tpl_etude",
        "ste_tpl_etude_desc",
        "graduation-cap",
        "#2563eb",
    ),
    ("dev", "ste_tpl_dev", "ste_tpl_dev_desc", "code", "#f97316"),
];

#[derive(Serialize)]
pub(super) struct Wizard {
    pub(super) slug: String,
    pub(super) base_url: String,
    kinds: Vec<Kind>,
}

#[derive(Serialize)]
pub(super) struct Kind {
    pub(super) key: &'static str,
    pub(super) label: String,
    pub(super) description: String,
    icon: &'static str,
    pub(super) accent: &'static str,
}

pub(super) fn wizard(state: &SiteState) -> Wizard {
    Wizard {
        slug: state.suggested_slug.clone().unwrap_or_default(),
        base_url: state.base_url.clone(),
        kinds: KINDS
            .iter()
            .map(|(key, label, description, icon, accent)| Kind {
                key,
                label: text(label),
                description: text(description),
                icon,
                accent,
            })
            .collect(),
    }
}
