//! The addresses this crate answers, under `/dashboard/{guild_id}/staff-server`.
use runique::prelude::*;

use super::{
    add_mapping, change_setting, link_server, remove_link, remove_mapping, staff_server, sync_roles,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/staff-server" => page(staff_server).post(link_server), name = "server_staff_server",
        "/dashboard/{guild_id}/staff-server/{link_id}/mappings" => post(add_mapping), name = "server_staff_server_mappings",
        "/dashboard/{guild_id}/staff-server/{link_id}/mappings/{mapping_id}/remove" => post(remove_mapping), name = "server_staff_server_mapping_remove",
        "/dashboard/{guild_id}/staff-server/{link_id}/remove" => post(remove_link), name = "server_staff_server_remove",
        "/dashboard/{guild_id}/staff-server/{link_id}/settings/{setting}" => post(change_setting), name = "server_staff_server_setting",
        "/dashboard/{guild_id}/staff-server/{link_id}/sync" => post(sync_roles), name = "server_staff_server_sync",
    }
}
