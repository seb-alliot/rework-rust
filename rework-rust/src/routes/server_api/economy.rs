//! `/api/dashboard/guilds/{guild_id}/economy`, `/quests`, `/ranked` and
//! `/lotteries`: the game of the server and what members earn.
use crate::{
    bot::relay::forward_to_bot,
    guild::{
        economy::{gambling, rpg_channels},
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
        "/api/dashboard/guilds/{guild_id}/economy/rpg-channels" => get(rpg_channels::read).put(rpg_channels::write), name = "economy_rpg_channels",
        "/api/dashboard/guilds/{guild_id}/economy/gambling" => get(gambling::read).put(gambling::write), name = "economy_gambling",
    }
}
