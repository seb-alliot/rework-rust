//! The addresses this crate answers.
use runique::prelude::*;

use super::{apply_modules, modules, switch_module, switch_module_in_place};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/modules" => page(modules), name = "server_modules",
        "/dashboard/{guild_id}/modules/{module_id}" => post(switch_module), name = "server_module",
        "/dashboard/{guild_id}/modules/{module_id}/{change}" => post(switch_module_in_place), name = "server_module_change",
        "/dashboard/{guild_id}/module-presets" => post(apply_modules), name = "server_module_presets",
        "/dashboard/{guild_id}/automations" => page(modules), name = "server_automations",
    }
}
