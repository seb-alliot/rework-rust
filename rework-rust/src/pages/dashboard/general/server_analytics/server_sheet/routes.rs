//! The addresses this crate answers, under `/dashboard/{guild_id}/analytics`.
use runique::prelude::*;

use crate::server_sheet;
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/analytics/servers/{server_id}" => page(server_sheet), name = "server_other_server_sheet",
        "/dashboard/{guild_id}/analytics/servers/{server_id}/{tab}" => page(server_sheet), name = "server_other_server_sheet_tab",
    }
}
