//! What a server shows anyone, under its own address: each page answers 404 to
//! what isn't the id of a server.
use super::page;
use crate::pages::public_pages::server;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/{guild_id}/news" => page(server::news::news), name = "public_news_page",
        "/{guild_id}/leveling/classement" => page(server::leveling::leveling), name = "public_leveling_page",
        "/{guild_id}/leveling/classement/{user_id}" => page(server::leveling::leveling), name = "public_leveling_member_page",
        "/{guild_id}/prestige/classement" => page(server::prestige::prestige), name = "public_prestige_page",
        "/{guild_id}/leveling/clan" => page(server::clans::war::clan), name = "public_leveling_clan_page",
        "/{guild_id}/clan" => page(server::clans::war::clan), name = "public_clan_page",
        "/{guild_id}/rpg" => page(server::clans::rpg::quests_and_raid), name = "public_rpg_page",
        "/{guild_id}/clan-rpg" => page(server::clans::board::board), name = "public_clan_board_page",
        "/{guild_id}/giveaways" => page(server::giveaways::giveaways), name = "public_giveaways_page",
        "/{guild_id}/giveaways/{giveaway_id}" => page(server::giveaways::giveaways), name = "public_giveaway_page",
        "/{guild_id}/lotteries" => page(server::lotteries::lotteries), name = "public_lotteries_page",
        "/{guild_id}/lotteries/{lottery_id}" => page(server::lotteries::lotteries), name = "public_lottery_page",
        "/{guild_id}/tournaments/{event_id}" => page(server::events::tournament::tournament), name = "public_event_tournament_page",
        "/{guild_id}/brackets/{tournament_id}" => page(server::bracket::bracket), name = "public_bracket_page",
        "/{guild_id}/quiz/{event_id}" => page(server::events::quiz::quiz), name = "public_quiz_page",
        "/{guild_id}/quiz/{event_id}/presentation" => page(server::events::quiz::presentation), name = "public_quiz_presentation_page",
    }
}
