//! The addresses this crate answers.
use runique::prelude::*;

use super::{home, kept_layouts, writes};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}" => page(home), name = "server_home",
        "/dashboard/{guild_id}/home/presets" => get(kept_layouts::read), name = "server_home_presets",
        "/dashboard/{guild_id}/home/presets/save" => post(writes::keep_layout), name = "server_home_keep_layout",
        "/dashboard/{guild_id}/home/presets/import" => post(writes::import_layout), name = "server_home_import_layout",
        "/dashboard/{guild_id}/home/presets/shared/{token}" => post(writes::import_shared), name = "server_home_import_shared",
        "/dashboard/{guild_id}/home/presets/{preset_id}/{deed}" => post(writes::act_on_layout), name = "server_home_act_on_layout",
        "/dashboard/{guild_id}/home/layout/save" => post(writes::save_layout), name = "server_home_save_layout",
        "/dashboard/{guild_id}/home/todo/{deed}" => post(writes::put_task_aside), name = "server_home_dismiss_task",
        "/dashboard/{guild_id}/home/notifications/{notification_id}/read" => post(writes::read_notification), name = "server_home_read_notification",
        "/dashboard/{guild_id}/home/language" => post(writes::save_language), name = "server_home_language",
        "/dashboard/{guild_id}/home/timezone" => post(writes::save_timezone), name = "server_home_timezone",
    }
}
