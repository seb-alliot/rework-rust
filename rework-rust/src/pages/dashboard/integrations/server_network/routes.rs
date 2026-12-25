//! The addresses this crate answers, under `/dashboard/{guild_id}/network`.
use runique::prelude::*;

use super::{attach, create_network, network, remove};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/network" => page(network).post(create_network), name = "server_network",
        "/dashboard/{guild_id}/network/guilds" => post(attach), name = "server_network_guilds",
        "/dashboard/{guild_id}/network/guilds/{target_guild_id}/remove" => post(remove), name = "server_network_guild_remove",
    }
}
