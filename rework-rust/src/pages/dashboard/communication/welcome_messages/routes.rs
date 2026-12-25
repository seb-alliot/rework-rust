//! The addresses this crate answers.
use runique::prelude::*;

use super::{
    announcement, change_experiment, create_experiment, new_page, new_step, new_version,
    rescan_roles, save_pages, save_settings, save_steps, ship_version, welcome,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/announcement" => page(announcement), name = "server_announcement",
        "/dashboard/{guild_id}/announcement/{tab}" => page(announcement), name = "server_announcement_tab",
        "/dashboard/{guild_id}/welcome" => page(welcome), name = "server_welcome",
        "/dashboard/{guild_id}/welcome/{tab}" => page(welcome), name = "server_welcome_tab",
        "/dashboard/{guild_id}/announcement/{tab}/save" => post(save_settings), name = "server_announcement_save",
        "/dashboard/{guild_id}/announcement/autoroles/rescan" => post(rescan_roles), name = "server_announcement_rescan",
        "/dashboard/{guild_id}/announcement/experiments/tests/new" => post(create_experiment), name = "server_announcement_create_test",
        "/dashboard/{guild_id}/announcement/experiments/tests/{test_id}/{deed}" => post(change_experiment), name = "server_announcement_change_test",
        "/dashboard/{guild_id}/announcement/experiments/tests/{test_id}/versions/{version}/ship" => post(ship_version), name = "server_announcement_ship_version",
        "/dashboard/{guild_id}/announcement/experiments/versions/new" => page(new_version), name = "server_announcement_new_version",
        "/dashboard/{guild_id}/announcement/thread/pages/new" => page(new_page), name = "server_announcement_new_page",
        "/dashboard/{guild_id}/announcement/thread/pages/save" => post(save_pages), name = "server_announcement_save_pages",
        "/dashboard/{guild_id}/announcement/thread/steps/new" => page(new_step), name = "server_announcement_new_step",
        "/dashboard/{guild_id}/announcement/thread/steps/save" => post(save_steps), name = "server_announcement_save_steps",
    }
}
