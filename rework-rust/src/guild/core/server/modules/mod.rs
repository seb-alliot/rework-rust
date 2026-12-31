//! The bot's modules.
//!
//! `modules.json` is the registry of `packages/contracts` (`MODULE_REGISTRY`),
//! with `free` for the modules of the free plan (`FREE_MODULES`).
pub mod states;
pub mod switch;
pub mod usage;
mod written;

pub use usage::read as read_usage;

use runique::prelude::{Deserialize, HashMap, LazyLock, serde_json};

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

/// Each module under its key, then under its older ones.
static BY_KEY: LazyLock<HashMap<&'static str, &'static Module>> = LazyLock::new(|| {
    let mut by_key = HashMap::new();
    let keys = MODULES.iter().map(|module| (&module.key, module));
    let aliases = MODULES
        .iter()
        .flat_map(|module| module.aliases.iter().map(move |alias| (alias, module)));
    for (key, module) in keys.chain(aliases) {
        by_key.entry(key.as_str()).or_insert(module);
    }
    by_key
});

/// What each module needs, at any depth.
static REQUIREMENTS: LazyLock<HashMap<&'static str, Vec<&'static Module>>> = LazyLock::new(|| {
    MODULES
        .iter()
        .map(|module| (module.key.as_str(), requirements_of(module)))
        .collect()
});

/// The modules that stop with each module others need.
static DEPENDENTS: LazyLock<HashMap<&'static str, Vec<&'static str>>> = LazyLock::new(|| {
    let mut dependents: HashMap<&str, Vec<&str>> = HashMap::new();
    for module in MODULES.iter() {
        for required in requirements(module) {
            if required.key != module.key {
                dependents
                    .entry(&required.key)
                    .or_default()
                    .push(&module.key);
            }
        }
    }
    dependents
});

/// The module of a key, an older one included.
pub fn find(key: &str) -> Option<&'static Module> {
    BY_KEY.get(key).copied()
}

pub fn is_restricted(key: &str) -> bool {
    find(key).is_some_and(|module| module.restricted)
}

/// What a module needs, at any depth.
fn requirements(module: &Module) -> &'static [&'static Module] {
    REQUIREMENTS
        .get(module.key.as_str())
        .map_or(&[], Vec::as_slice)
}

fn requirements_of(module: &'static Module) -> Vec<&'static Module> {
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
pub fn dependents(key: &str) -> &'static [&'static str] {
    DEPENDENTS.get(key).map_or(&[], Vec::as_slice)
}
