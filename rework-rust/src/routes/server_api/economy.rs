//! `/api/dashboard/guilds/{guild_id}/economy`, `/quests`, `/ranked` and
//! `/lotteries`: the game of the server and what members earn.
use crate::{
    bot::relay::forward_to_bot,
    guild::{
        drops,
        economy::{
            adventure_events, bestiary_export, gambling, inventories, items, quests as game_quests,
            recipes, rpg_channels, settings as game_settings, shop,
        },
        lotteries, prestige, quests,
    },
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/quests" => get(quests::read).post(quests::write), name = "quests",
        "/api/dashboard/guilds/{guild_id}/quests/{quest_id}" => patch(quests::change).delete(quests::remove), name = "quest",
        "/api/dashboard/guilds/{guild_id}/ranked/events" => get(prestige::events::read).post(prestige::events::add), name = "ranked_events",
        "/api/dashboard/guilds/{guild_id}/ranked/events/{event_id}" => delete(prestige::events::cancel), name = "ranked_event",
        // `lotteries/overview`, which the bot answers, has the shape of a lottery's address.
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}" => delete(lotteries::remove).get(forward_to_bot).put(forward_to_bot), name = "lottery",
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}/winners/{winner_id}/delivered" => post(lotteries::deliver), name = "lottery_prize_delivered",
        // The winners of a drop are named by Discord: the bot keeps `drops/history/{drop_id}`.
        "/api/dashboard/guilds/{guild_id}/drops/history" => get(drops::history::read), name = "drop_history",
        "/api/dashboard/guilds/{guild_id}/economy/rpg-channels" => get(rpg_channels::read).put(rpg_channels::write), name = "economy_rpg_channels",
        "/api/dashboard/guilds/{guild_id}/economy/gambling" => get(gambling::read).put(gambling::write), name = "economy_gambling",
        // The bot keeps writing the game: it checks it with the rules of its commands.
        "/api/dashboard/guilds/{guild_id}/economy/config" => get(game_settings::read).patch(forward_to_bot), name = "economy_settings",
        "/api/dashboard/guilds/{guild_id}/economy/items" => get(items::read).post(forward_to_bot), name = "economy_items",
        "/api/dashboard/guilds/{guild_id}/economy/quests" => get(game_quests::read).post(forward_to_bot), name = "economy_quests",
        "/api/dashboard/guilds/{guild_id}/economy/recipes" => get(recipes::read).post(forward_to_bot), name = "economy_recipes",
        "/api/dashboard/guilds/{guild_id}/economy/events" => get(adventure_events::read).post(forward_to_bot), name = "economy_adventure_events",
        "/api/dashboard/guilds/{guild_id}/economy/players/{user_id}/inventory" => get(inventories::read).post(forward_to_bot), name = "economy_player_inventory",
        "/api/dashboard/guilds/{guild_id}/economy/monsters/export" => get(bestiary_export::read), name = "economy_bestiary_export",
        // The shop of the server: its page, its offers' roles and its orders stay with the bot.
        "/api/shop-admin/{guild_id}/settings" => put(shop::settings::write), name = "shop_settings",
        "/api/shop-admin/{guild_id}/offers/reorder" => post(shop::offers::reorder), name = "shop_offers_order",
        "/api/shop-admin/{guild_id}/offers/{offer_id}" => delete(shop::offers::remove).patch(forward_to_bot), name = "shop_offer",
        "/api/shop-admin/{guild_id}/codes" => post(shop::promo_codes::create), name = "shop_promo_codes",
        "/api/shop-admin/{guild_id}/codes/{code_id}" => patch(shop::promo_codes::change).delete(shop::promo_codes::remove), name = "shop_promo_code",
    }
}
