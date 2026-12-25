//! The bot's modules.
//!
//! `modules.json` is the registry of `packages/contracts` (`MODULE_REGISTRY`),
//! with `free` for the modules of the free plan (`FREE_MODULES`).
pub mod presets;
pub mod states;
pub mod switch;

use runique::prelude::{Deserialize, LazyLock, serde_json};

pub use base_database::plan;
use plan::FREE;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Module {
    pub key: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub icon: String,
    /// Can't be turned off.
    #[serde(default)]
    pub core: bool,
    #[serde(default)]
    default_enabled: bool,
    /// Withdrawn from the product: off everywhere, its data kept.
    #[serde(default)]
    pub paused: bool,
    /// Decides on its own who reaches it: no role rule applies.
    #[serde(default)]
    restricted: bool,
    #[serde(default)]
    free: bool,
    /// The column of `guilds` that held its state before the registry.
    legacy_field: Option<String>,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    pub requires: Vec<String>,
    pub settings_path: Option<String>,
}

impl Module {
    /// Whether a plan opens the module: the paid ones open them all.
    pub fn is_in(&self, plan: &str) -> bool {
        self.core || self.free || plan != FREE
    }
}

pub static MODULES: LazyLock<Vec<Module>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("modules.json")).expect("the module registry is valid")
});

/// The module of a key, an older one included.
pub fn find(key: &str) -> Option<&'static Module> {
    MODULES.iter().find(|module| module.key == key).or_else(|| {
        MODULES
            .iter()
            .find(|module| module.aliases.iter().any(|alias| alias == key))
    })
}

pub fn is_restricted(key: &str) -> bool {
    find(key).is_some_and(|module| module.restricted)
}

/// What a module needs, at any depth.
fn requirements(module: &Module) -> Vec<&'static Module> {
    let mut found: Vec<&'static Module> = Vec::new();
    let mut next: Vec<&str> = module.requires.iter().map(String::as_str).collect();
    while let Some(key) = next.pop() {
        if let Some(required) = find(key)
            && !found.iter().any(|known| known.key == required.key)
        {
            next.extend(required.requires.iter().map(String::as_str));
            found.push(required);
        }
    }
    found
}

/// The modules that stop with the module `key`.
pub fn dependents(key: &str) -> Vec<&'static str> {
    MODULES
        .iter()
        .filter(|module| module.key != key)
        .filter(|module| {
            requirements(module)
                .iter()
                .any(|required| required.key == key)
        })
        .map(|module| module.key.as_str())
        .collect()
}
