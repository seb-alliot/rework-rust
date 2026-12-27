//! The addresses this crate answers, under `/dashboard/{guild_id}/network`.
use runique::prelude::*;

use super::{attach, change_grade, create_network, network, network_team, remove, sync_group};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/network" => page(network).post(create_network), name = "server_network",
        "/dashboard/{guild_id}/network/guilds" => post(attach), name = "server_network_guilds",
        "/dashboard/{guild_id}/network/guilds/{target_guild_id}/remove" => post(remove), name = "server_network_guild_remove",
        "/dashboard/{guild_id}/network/guilds/{target_guild_id}/sync" => post(sync_group), name = "server_network_guild_sync",
        "/dashboard/{guild_id}/network/teams/{team_guild_id}" => get(network_team), name = "server_network_team",
        "/dashboard/{guild_id}/network/teams/{team_guild_id}/{user_id}" => post(change_grade), name = "server_network_team_grade",
    }
}
