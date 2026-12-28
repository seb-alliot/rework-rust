//! The addresses this crate answers, under `/dashboard/{guild_id}/userSettings`.
use runique::prelude::*;

use super::{user_settings, writes};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/userSettings" => page(user_settings), name = "server_user_settings",
        "/dashboard/{guild_id}/userSettings/{tab}" => page(user_settings), name = "server_user_settings_tab",
        "/dashboard/{guild_id}/userSettings/looks/save" => post(writes::save_looks), name = "server_user_settings_save_looks",
        "/dashboard/{guild_id}/userSettings/notifications/save" => post(writes::save_family), name = "server_user_settings_save_family",
        "/dashboard/{guild_id}/userSettings/widget/{deed}" => post(writes::act_on_widget), name = "server_user_settings_widget",
    }
}
