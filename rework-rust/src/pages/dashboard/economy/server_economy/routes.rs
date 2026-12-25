//! The addresses this crate answers.
use runique::prelude::*;

use super::{economy, quick_setup, shop_writes, writes};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/economy" => page(economy), name = "server_economy",
        "/dashboard/{guild_id}/economy-setup" => page(quick_setup::quick_setup), name = "server_economy_setup",
        "/dashboard/{guild_id}/economy/{tab}" => page(economy), name = "server_economy_tab",
        "/dashboard/{guild_id}/economy/settings/save" => post(writes::save_settings), name = "server_economy_save_settings",
        "/dashboard/{guild_id}/economy/blackmarket/save" => post(writes::save_black_market), name = "server_economy_save_black_market",
        "/dashboard/{guild_id}/economy/module/{state}" => post(writes::switch), name = "server_economy_switch",
        "/dashboard/{guild_id}/economy-setup/save" => post(writes::save_pace), name = "server_economy_save_pace",
        "/dashboard/{guild_id}/economy/reset" => post(writes::start_over), name = "server_economy_reset",
        "/dashboard/{guild_id}/economy/items/save/{item_id}" => post(writes::save_item), name = "server_economy_save_item",
        "/dashboard/{guild_id}/economy/items/difficulty" => post(writes::change_prices), name = "server_economy_change_prices",
        "/dashboard/{guild_id}/economy/items/{item_id}/delete" => post(writes::delete_item), name = "server_economy_delete_item",
        "/dashboard/{guild_id}/economy/players/{user_id}/save" => post(writes::save_player), name = "server_economy_save_player",
        "/dashboard/{guild_id}/economy/players/{user_id}/items" => post(writes::give_item), name = "server_economy_give_item",
        "/dashboard/{guild_id}/economy/players/{user_id}/items/{item_id}/take/{quantity}" => post(writes::take_item), name = "server_economy_take_item",
        "/dashboard/{guild_id}/economy/boutique/settings" => post(shop_writes::save_settings), name = "server_economy_shop_settings",
        "/dashboard/{guild_id}/economy/boutique/offers/save/{offer_id}" => post(shop_writes::save_offer), name = "server_economy_shop_save_offer",
        "/dashboard/{guild_id}/economy/boutique/offers/{offer_id}/{deed}" => post(shop_writes::act_on_offer), name = "server_economy_shop_offer",
        "/dashboard/{guild_id}/economy/boutique/codes/save/{code_id}" => post(shop_writes::save_code), name = "server_economy_shop_save_code",
        "/dashboard/{guild_id}/economy/boutique/codes/{code_id}/{deed}" => post(shop_writes::act_on_code), name = "server_economy_shop_code",
        "/dashboard/{guild_id}/economy/boutique/orders/{order_id}/approve" => post(shop_writes::approve_order), name = "server_economy_shop_approve",
        "/dashboard/{guild_id}/economy/boutique/orders/{order_id}/refuse" => post(shop_writes::refuse_order), name = "server_economy_shop_refuse",
    }
}
