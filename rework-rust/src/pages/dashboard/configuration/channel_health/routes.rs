//! The addresses this crate answers, under `/dashboard/{guild_id}/channel-health`.
use runique::prelude::*;

use super::{
    apply_preset, change_channel, channel_health, resolve_alert, restore_channel, save_settings,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/channel-health" => page(channel_health).post(apply_preset), name = "server_channel_health",
        "/dashboard/{guild_id}/channel-health/{tab}" => page(channel_health).post(save_settings), name = "server_channel_health_tab",
        "/dashboard/{guild_id}/channel-health/overview/{change}" => post(change_channel), name = "server_channel_health_change",
        "/dashboard/{guild_id}/channel-health/alerts/{alert_id}" => post(resolve_alert), name = "server_channel_health_alert",
        "/dashboard/{guild_id}/channel-health/archives/restore" => post(restore_channel), name = "server_channel_health_restore",
    }
}
