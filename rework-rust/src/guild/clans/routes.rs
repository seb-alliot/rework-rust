//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/clans`.
use runique::prelude::*;

use super::{bets, changes, debts, settings};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        // Reading the clans follows the tasks under way, which the bot's memory holds.
        "/api/dashboard/guilds/{guild_id}/clans" => get(forward_to_bot).post(changes::create).patch(settings::save_settings), name = "clans",
        "/api/dashboard/guilds/{guild_id}/clans/{clan_id}" => put(changes::change).delete(changes::remove), name = "clan",
        // These move roles or write on Discord: the bot keeps them. Declared here, or
        // `{clan_id}` would hide them; a clan named like one of them is the bot's 404.
        "/api/dashboard/guilds/{guild_id}/clans/distribute" => post(forward_to_bot).put(forward_to_bot).delete(forward_to_bot), name = "clan_distribution",
        "/api/dashboard/guilds/{guild_id}/clans/clear" => post(forward_to_bot).put(forward_to_bot).delete(forward_to_bot), name = "clan_clearing",
        "/api/dashboard/guilds/{guild_id}/clans/rebalance" => post(forward_to_bot).put(forward_to_bot).delete(forward_to_bot), name = "clan_rebalancing",
        "/api/dashboard/guilds/{guild_id}/clans/points" => post(forward_to_bot).put(forward_to_bot).delete(forward_to_bot), name = "clan_points",
        "/api/dashboard/guilds/{guild_id}/clans/reset-season" => post(forward_to_bot).put(forward_to_bot).delete(forward_to_bot), name = "clan_season_end",
        "/api/dashboard/guilds/{guild_id}/clans/reset-all" => post(forward_to_bot).put(forward_to_bot).delete(forward_to_bot), name = "clan_full_reset",
        "/api/dashboard/guilds/{guild_id}/clans/rollback-season" => post(forward_to_bot).put(forward_to_bot).delete(forward_to_bot), name = "clan_season_rollback",
        "/api/dashboard/guilds/{guild_id}/clans/bets" => get(bets::read).put(forward_to_bot).delete(forward_to_bot), name = "clan_bets",
        "/api/dashboard/guilds/{guild_id}/clans/bets/debts/{user_id}" => delete(debts::clear), name = "clan_debt",
    }
}
