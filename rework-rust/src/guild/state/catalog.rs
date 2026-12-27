//! The modules, as the dashboard's "Modules" page lists them.
use runique::prelude::Serialize;

use base_writing::format::IsoDate;
use guild_core::modules::{self, MODULES, plan::PLAN_ON_SALE, states::States};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedModule {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    status: &'static str,
    uptime: u8,
    interactions: usize,
    last_sync: IsoDate,
    is_fixed: bool,
    category: &'static str,
    icon: &'static str,
    requires: Vec<&'static str>,
    dependents: &'static [&'static str],
    /// On, yet doing nothing: the page says which module it waits for.
    blocked_by: Vec<&'static str>,
    locked_by_plan: bool,
    required_plan: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    settings_path: Option<&'static str>,
}

pub fn modules_of(
    last_sync: IsoDate,
    plan: &str,
    running: &States,
    interactions: impl Fn(&str) -> usize,
) -> Vec<ListedModule> {
    MODULES
        .iter()
        .filter(|module| !module.paused)
        .map(|module| {
            let key = module.key.as_str();
            let enabled = running.get(key) != Some(&false);
            let locked = !module.is_in(plan);
            let requires: Vec<&str> = module
                .requires
                .iter()
                .map(|key| modules::find(key).map_or(key.as_str(), |module| module.key.as_str()))
                .collect();
            ListedModule {
                id: key,
                name: &module.name,
                description: &module.description,
                status: if enabled { "active" } else { "inactive" },
                uptime: if enabled { 100 } else { 0 },
                interactions: interactions(key),
                last_sync,
                is_fixed: module.core,
                category: &module.category,
                icon: &module.icon,
                dependents: modules::dependents(key),
                blocked_by: requires
                    .iter()
                    .copied()
                    .filter(|key| running.get(key) == Some(&false))
                    .collect(),
                requires,
                locked_by_plan: locked,
                required_plan: locked.then_some(PLAN_ON_SALE),
                settings_path: module.settings_path.as_deref(),
            }
        })
        .collect()
}
