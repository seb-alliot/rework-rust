//! The sections of the dashboard by category, as three parts of the page list
//! them.
use runique::prelude::Serialize;

use super::answer::Feature;
use base::common::writing::format::without_accents;
use page_modules::name_of;
use pages_core::dashboard::{
    layout::page_frame::ModuleState, shared::writing::translated_texts::text,
};

const OTHER: &str = "other";

/// `MODULE_CATEGORIES` of `packages/contracts`: their key, name and icon.
const CATEGORIES: [(&str, &str, &str); 8] = [
    ("core", "mgmt_cat_core", "layout-grid"),
    ("moderation", "mgmt_cat_moderation", "shield-check"),
    ("staff", "mgmt_cat_staff", "users"),
    ("community", "mgmt_cat_community", "sparkles"),
    ("content", "mgmt_cat_content", "message-square"),
    ("integrations", "mgmt_cat_integrations", "network"),
    ("cross_server", "mgmt_cat_cross_server", "network"),
    (OTHER, "mgmt_cat_other", "grid"),
];

/// Sections still in the database without being modules.
const FORMER: [(&str, &str); 2] = [
    ("content", "moderation"),
    ("mcp_integrations", "integrations"),
];

#[derive(Serialize)]
pub struct Group<T> {
    title: String,
    icon: &'static str,
    items: Vec<T>,
}

impl<T> Group<T> {
    /// A list that needs no category.
    pub fn untitled(items: Vec<T>) -> Self {
        Self {
            title: String::new(),
            icon: "",
            items,
        }
    }
}

/// The sections `search` finds, each shown as `shown` makes it.
pub fn grouped<T>(
    features: &[Feature],
    modules: &[ModuleState],
    search: &str,
    shown: impl Fn(&Feature) -> T,
) -> Vec<Group<T>> {
    let search = without_accents(search.trim());
    let found: Vec<_> = features
        .iter()
        .filter(|feature| {
            without_accents(&title_of(feature, modules)).contains(&search)
                || feature.feature_key.contains(&search)
        })
        .collect();
    CATEGORIES
        .iter()
        .map(|(category, title, icon)| Group {
            title: text(title),
            icon,
            items: found
                .iter()
                .filter(|feature| category_of(feature, modules) == *category)
                .map(|feature| shown(feature))
                .collect(),
        })
        .filter(|group| !group.items.is_empty())
        .collect()
}

/// The module's name, or the one the bot saved for what isn't a module.
pub fn title_of(feature: &Feature, modules: &[ModuleState]) -> String {
    if module_of(feature, modules).is_some() || feature.feature_name.is_empty() {
        name_of(&feature.feature_key)
    } else {
        feature.feature_name.clone()
    }
}

/// Whether the bot runs it; what isn't a module always does.
pub fn is_on(feature: &Feature, modules: &[ModuleState]) -> bool {
    module_of(feature, modules).is_none_or(ModuleState::is_on)
}

fn category_of<'a>(feature: &Feature, modules: &'a [ModuleState]) -> &'a str {
    let category = module_of(feature, modules)
        .map(|module| module.category.as_str())
        .or_else(|| {
            FORMER
                .iter()
                .find(|(key, _)| *key == feature.feature_key)
                .map(|(_, category)| *category)
        });
    category
        .filter(|category| CATEGORIES.iter().any(|(known, ..)| known == category))
        .unwrap_or(OTHER)
}

fn module_of<'a>(feature: &Feature, modules: &'a [ModuleState]) -> Option<&'a ModuleState> {
    modules
        .iter()
        .find(|module| module.id == feature.feature_key)
}
