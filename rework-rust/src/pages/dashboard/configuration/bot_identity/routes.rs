//! The addresses this crate answers, under `/dashboard/{guild_id}/custom-bot`.
use runique::prelude::*;

use super::{change_bot, connect_bot, custom_bot, save_profile};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/custom-bot" => page(custom_bot), name = "server_custom_bot",
        "/dashboard/{guild_id}/custom-bot/token" => post(connect_bot), name = "server_custom_bot_token",
        "/dashboard/{guild_id}/custom-bot/profile" => post(save_profile), name = "server_custom_bot_profile",
        "/dashboard/{guild_id}/custom-bot/{change}" => post(change_bot), name = "server_custom_bot_change",
    }
}
