//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/clans`,
//! and those of the public page.
use runique::prelude::*;

use super::{
    bets, changes, debts,
    group_tasks::{clearing, distribution},
    hand_given_points, overview, public_page, rebalancing, seasons, settings,
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/clans" => get(overview::read).post(changes::create).patch(settings::save_settings), name = "clans",
        "/api/dashboard/guilds/{guild_id}/clans/{clan_id}" => put(changes::change).delete(changes::remove), name = "clan",
        "/api/dashboard/guilds/{guild_id}/clans/distribute" => post(distribution::distribute), name = "clan_distribution",
        "/api/dashboard/guilds/{guild_id}/clans/clear" => post(clearing::clear), name = "clan_clearing",
        "/api/dashboard/guilds/{guild_id}/clans/rebalance" => post(rebalancing::launch), name = "clan_rebalancing",
        "/api/dashboard/guilds/{guild_id}/clans/rebalance/preview" => post(rebalancing::preview), name = "clan_rebalancing_preview",
        "/api/dashboard/guilds/{guild_id}/clans/points" => post(hand_given_points::give_points), name = "clan_points",
        "/api/dashboard/guilds/{guild_id}/clans/reset-season" => post(seasons::reset_season), name = "clan_season_end",
        "/api/dashboard/guilds/{guild_id}/clans/reset-all" => post(seasons::reset_all), name = "clan_full_reset",
        "/api/dashboard/guilds/{guild_id}/clans/rollback-season" => post(seasons::roll_back), name = "clan_season_rollback",
        "/api/dashboard/guilds/{guild_id}/clans/bets" => get(bets::read), name = "clan_bets",
        "/api/dashboard/guilds/{guild_id}/clans/bets/debts/{user_id}" => delete(debts::clear), name = "clan_debt",
        "/api/public/guilds/{guild_id}/clans" => get(public_page::read), name = "public_clans",
        "/api/public/guilds/{guild_id}/clans/search" => get(public_page::search), name = "public_clans_search",
    }
}
