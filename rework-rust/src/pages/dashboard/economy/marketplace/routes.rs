//! The addresses this crate answers, under `/dashboard/{guild_id}/marketplace`.
use runique::prelude::*;

use super::marketplace;
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/marketplace" => page(marketplace), name = "server_marketplace",
        "/dashboard/{guild_id}/marketplace/{tab}" => page(marketplace), name = "server_marketplace_tab",
    }
}
