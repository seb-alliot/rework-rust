//! The addresses this crate answers, under `/dashboard/{guild_id}/logs`.
use runique::prelude::*;

use super::{discord_logs, save_routing, save_settings, try_event};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/logs" => page(discord_logs), name = "server_logs",
        "/dashboard/{guild_id}/logs/{tab}" => page(discord_logs).post(save_settings), name = "server_logs_tab",
        "/dashboard/{guild_id}/logs/config/events" => post(save_routing), name = "server_logs_routing",
        "/dashboard/{guild_id}/logs/config/events/{event_type}/test" => post(try_event), name = "server_logs_trial",
    }
}
