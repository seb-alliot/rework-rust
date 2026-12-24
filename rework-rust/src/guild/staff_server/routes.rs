//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/staff-server`.
use runique::prelude::*;

use super::{channels, linked_servers, links, role_mappings};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/staff-server" => get(linked_servers::read).post(forward_to_bot), name = "staff_servers",
        "/api/dashboard/guilds/{guild_id}/staff-server/channels" => get(channels::read), name = "staff_server_channels",
        "/api/dashboard/guilds/{guild_id}/staff-server/{link_id}" => patch(links::change).delete(links::remove), name = "staff_server_link",
        "/api/dashboard/guilds/{guild_id}/staff-server/{link_id}/mappings" => post(role_mappings::add), name = "staff_server_role_mappings",
        "/api/dashboard/guilds/{guild_id}/staff-server/{link_id}/mappings/{mapping_id}" => delete(role_mappings::remove), name = "staff_server_role_mapping",
    }
}
