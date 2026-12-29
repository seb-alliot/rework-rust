//! The addresses this crate answers, under `/dashboard/{guild_id}/marketplace`.
use runique::prelude::*;

use super::{marketplace, save_rules, withdraw};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/marketplace" => page(marketplace), name = "server_marketplace",
        "/dashboard/{guild_id}/marketplace/{tab}" => page(marketplace), name = "server_marketplace_tab",
        "/dashboard/{guild_id}/marketplace/listings/{listing_id}/withdraw" => post(withdraw), name = "server_marketplace_withdraw",
        "/dashboard/{guild_id}/marketplace/rules" => post(save_rules), name = "server_marketplace_save_rules",
    }
}
