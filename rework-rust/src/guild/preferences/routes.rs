//! The addresses this crate answers.
use runique::prelude::*;

use super::{
    layout_presets, read, save_preferences,
    widget::{self, pushing},
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/presets/shared/{share_token}" => get(layout_presets::read_shared), name = "shared_layout_preset",
        "/api/dashboard/guilds/{guild_id}/user-settings" => get(read).put(save_preferences), name = "user_settings",
        "/api/dashboard/guilds/{guild_id}/layout-presets" => get(layout_presets::read).post(layout_presets::create), name = "layout_presets",
        "/api/dashboard/guilds/{guild_id}/layout-presets/import" => post(layout_presets::import), name = "layout_preset_import",
        "/api/dashboard/guilds/{guild_id}/layout-presets/{preset_id}" => delete(layout_presets::remove), name = "layout_preset",
        "/api/dashboard/guilds/{guild_id}/layout-presets/{preset_id}/share" => post(layout_presets::share), name = "layout_preset_share",
        "/api/dashboard/guilds/{guild_id}/layout-presets/{preset_id}/apply" => post(layout_presets::apply), name = "layout_preset_apply",
        "/api/dashboard/guilds/{guild_id}/widget" => get(widget::read), name = "widget",
        "/api/dashboard/guilds/{guild_id}/widget/activate" => post(pushing::activate), name = "widget_activation",
        "/api/dashboard/guilds/{guild_id}/widget/deactivate" => post(pushing::deactivate), name = "widget_deactivation",
        "/api/dashboard/guilds/{guild_id}/widget/refresh" => post(pushing::refresh), name = "widget_refresh",
        "/api/dashboard/guilds/{guild_id}/widget/refresh-all" => post(pushing::refresh_all), name = "widget_refresh_all",
        "/api/dashboard/guilds/{guild_id}/widget/rotate-token" => post(widget::renew_token), name = "widget_token",
    }
}
