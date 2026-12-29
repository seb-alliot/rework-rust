//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/staff-server`.
use runique::prelude::*;

use super::{channels, linked_servers, links, new_link, role_mappings, role_sync};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/staff-server" => get(linked_servers::read).post(new_link::add), name = "staff_servers",
        "/api/dashboard/guilds/{guild_id}/staff-server/channels" => get(channels::read), name = "staff_server_channels",
        "/api/dashboard/guilds/{guild_id}/staff-server/{link_id}" => patch(links::change).delete(links::remove), name = "staff_server_link",
        "/api/dashboard/guilds/{guild_id}/staff-server/{link_id}/sync" => post(role_sync::sync), name = "staff_server_sync",
        "/api/dashboard/guilds/{guild_id}/staff-server/{link_id}/mappings" => post(role_mappings::add), name = "staff_server_role_mappings",
        "/api/dashboard/guilds/{guild_id}/staff-server/{link_id}/mappings/{mapping_id}" => delete(role_mappings::remove), name = "staff_server_role_mapping",
    }
}
