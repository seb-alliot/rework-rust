//! What the pages, the tabs and the modules counted by the statistics are
//! called: they are counted by their address and their key.
use dashboard_frame::layout::{
    page_tabs::tabs_of,
    side_menu::{Declared, declared},
};
use guild_core::modules;
use tools::writing::translated_texts::text;

/// The commands of no module.
pub const GENERAL: &str = "core";

/// Those the menu doesn't have.
const BESIDE_MENU: [Declared; 3] = [
    Declared {
        path: "/profile",
        name: "nav_my_profile",
        feature: None,
        is_beta: false,
    },
    Declared {
        path: "/userSettings",
        name: "nav_user_settings",
        feature: None,
        is_beta: false,
    },
    Declared {
        path: "/servers",
        name: "cns_an_use_my_servers",
        feature: Some("servers"),
        is_beta: false,
    },
];

fn page_where(is_it: impl Fn(&Declared) -> bool) -> Option<String> {
    let page = declared().chain(BESIDE_MENU).find(is_it);
    page.map(|page| text(page.name))
}

/// The name of a page, or its address when it was withdrawn.
pub fn page_name(path: &str) -> String {
    page_where(|page| page.path == path).unwrap_or_else(|| path.to_string())
}

/// The name of a module in the language of the page.
pub fn module_name(key: &str) -> String {
    if key == GENERAL {
        return text("cns_an_mod_general");
    }
    match modules::find(key) {
        Some(module) => text(&format!("mod_{}_name", module.key)),
        None => key.to_string(),
    }
}

/// The name of the module of a page: some sections aren't one, and are called as
/// their first page.
pub fn feature_name(feature: &str) -> String {
    if feature.is_empty() {
        return text("cns_an_use_no_feature");
    }
    if modules::find(feature).is_some() {
        return module_name(feature);
    }
    page_where(|page| page.feature == Some(feature)).unwrap_or_else(|| feature.to_string())
}

/// The name of a tab, or its id when the page has it no more.
pub fn tab_name(path: &str, id: &str) -> String {
    let tab = tabs_of(path).iter().find(|tab| tab.id == id);
    tab.map_or_else(|| id.to_string(), |tab| text(tab.name))
}
