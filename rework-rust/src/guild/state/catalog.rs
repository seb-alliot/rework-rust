//! The modules, as the dashboard's "Modules" page lists them.
use runique::prelude::serde_json::{Value, json};

use base::common::writing::format::iso_date;
use entities_servers::guild;
use guild_core::modules::{self, MODULES, plan::PLAN_ON_SALE, states::States};

pub fn modules_of(
    guild: &guild::Model,
    plan: &str,
    running: &States,
    interactions: impl Fn(&str) -> usize,
) -> Vec<Value> {
    let last_sync = iso_date(&guild.updated_at);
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
            // On, yet doing nothing: the page says which module it waits for.
            let blocked_by: Vec<&str> = requires
                .iter()
                .copied()
                .filter(|key| running.get(key) == Some(&false))
                .collect();
            let mut item = json!({
                "id": key,
                "name": module.name,
                "description": module.description,
                "status": if enabled { "active" } else { "inactive" },
                "uptime": if enabled { 100 } else { 0 },
                "interactions": interactions(key),
                "lastSync": last_sync,
                "isFixed": module.core,
                "category": module.category,
                "icon": module.icon,
                "requires": requires,
                "dependents": modules::dependents(key),
                "blockedBy": blocked_by,
                "lockedByPlan": locked,
                "requiredPlan": locked.then_some(PLAN_ON_SALE),
            });
            if let Some(path) = &module.settings_path {
                item["settingsPath"] = path.as_str().into();
            }
            item
        })
        .collect()
}
