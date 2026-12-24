//! What the members earn and spend: `pages/dashboard/economy/`, without the
//! adventure (`rpg.rs`).
use super::page;
use crate::pages::dashboard::economy;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/economy" => page(economy::server_economy::economy), name = "server_economy",
        "/dashboard/{guild_id}/economy-setup" => page(economy::server_economy::quick_setup::quick_setup), name = "server_economy_setup",
        "/dashboard/{guild_id}/economy/{tab}" => page(economy::server_economy::economy), name = "server_economy_tab",
        "/dashboard/{guild_id}/marketplace" => page(economy::marketplace::marketplace), name = "server_marketplace",
        "/dashboard/{guild_id}/marketplace/{tab}" => page(economy::marketplace::marketplace), name = "server_marketplace_tab",
        "/dashboard/{guild_id}/quests" => page(economy::quests::quests), name = "server_quests",
        "/dashboard/{guild_id}/lotteries" => page(economy::lotteries::lotteries), name = "server_lotteries",
        "/dashboard/{guild_id}/economy/settings/save" => post(economy::server_economy::writes::save_settings), name = "server_economy_save_settings",
        "/dashboard/{guild_id}/economy/blackmarket/save" => post(economy::server_economy::writes::save_black_market), name = "server_economy_save_black_market",
        "/dashboard/{guild_id}/economy/module/{state}" => post(economy::server_economy::writes::switch), name = "server_economy_switch",
        "/dashboard/{guild_id}/economy-setup/save" => post(economy::server_economy::writes::save_pace), name = "server_economy_save_pace",
        "/dashboard/{guild_id}/economy/reset" => post(economy::server_economy::writes::start_over), name = "server_economy_start_over",
        "/dashboard/{guild_id}/economy/items/save/{item_id}" => post(economy::server_economy::writes::save_item), name = "server_economy_save_item",
        "/dashboard/{guild_id}/economy/items/difficulty" => post(economy::server_economy::writes::change_prices), name = "server_economy_change_prices",
        "/dashboard/{guild_id}/economy/items/{item_id}/delete" => post(economy::server_economy::writes::delete_item), name = "server_economy_delete_item",
        "/dashboard/{guild_id}/economy/players/{user_id}/save" => post(economy::server_economy::writes::save_player), name = "server_economy_save_player",
        "/dashboard/{guild_id}/economy/players/{user_id}/items" => post(economy::server_economy::writes::give_item), name = "server_economy_give_item",
        "/dashboard/{guild_id}/economy/players/{user_id}/items/{item_id}/take/{quantity}" => post(economy::server_economy::writes::take_item), name = "server_economy_take_item",
        "/dashboard/{guild_id}/economy/boutique/settings" => post(economy::server_economy::shop_writes::save_settings), name = "server_economy_shop_settings",
        "/dashboard/{guild_id}/economy/boutique/offers/save/{offer_id}" => post(economy::server_economy::shop_writes::save_offer), name = "server_economy_shop_save_offer",
        "/dashboard/{guild_id}/economy/boutique/offers/{offer_id}/{deed}" => post(economy::server_economy::shop_writes::act_on_offer), name = "server_economy_shop_offer",
        "/dashboard/{guild_id}/economy/boutique/codes/save/{code_id}" => post(economy::server_economy::shop_writes::save_code), name = "server_economy_shop_save_code",
        "/dashboard/{guild_id}/economy/boutique/codes/{code_id}/{deed}" => post(economy::server_economy::shop_writes::act_on_code), name = "server_economy_shop_code",
        "/dashboard/{guild_id}/economy/boutique/orders/{order_id}/approve" => post(economy::server_economy::shop_writes::approve_order), name = "server_economy_shop_approve",
        "/dashboard/{guild_id}/economy/boutique/orders/{order_id}/refuse" => post(economy::server_economy::shop_writes::refuse_order), name = "server_economy_shop_refuse",
        "/dashboard/{guild_id}/lotteries/{list}/line" => page(economy::lotteries::lines::line), name = "server_lotteries_line",
        "/dashboard/{guild_id}/lotteries/save/{lottery_id}" => post(economy::lotteries::writes::save), name = "server_lotteries_save",
        "/dashboard/{guild_id}/lotteries/{lottery_id}/{deed}" => post(economy::lotteries::writes::act), name = "server_lotteries_act",
        "/dashboard/{guild_id}/lotteries/{lottery_id}/requests/{request_id}/{deed}" => post(economy::lotteries::writes::act_on_request), name = "server_lotteries_request",
        "/dashboard/{guild_id}/lotteries/{lottery_id}/winners/{winner_id}/{deed}" => post(economy::lotteries::writes::act_on_winner), name = "server_lotteries_winner",
        "/dashboard/{guild_id}/quests/rewards/line" => page(economy::quests::writes::new_reward), name = "server_quests_new_reward",
        "/dashboard/{guild_id}/quests/save/{quest_id}" => post(economy::quests::writes::save), name = "server_quests_save",
        "/dashboard/{guild_id}/quests/{quest_id}/{deed}" => post(economy::quests::writes::act), name = "server_quests_act",
    }
}
