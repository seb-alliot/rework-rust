//! The addresses this crate answers.
use runique::prelude::*;

use super::{appeal, form, server, support, transcript, verification, wrapped};
use dashboard_frame::not_found::page;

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
        "/{guild_id}/quiz/{event_id}/{question_id}/answer" => post(server::events::quiz::writes::answer), name = "public_quiz_answer",
        "/{guild_id}/quiz/{event_id}/presentation" => page(server::events::quiz::presentation), name = "public_quiz_presentation_page",
        "/form/{form_id}" => page(form::public_form), name = "public_form_page",
        "/form/{form_id}/submit" => post(form::submit), name = "public_form_submit",
        "/appeal/{guild_id}" => page(appeal::public_appeal), name = "public_appeal_page",
        "/appeal/{guild_id}/submit" => post(appeal::writes::submit), name = "public_appeal_submit",
        "/appeal/{guild_id}/respond" => post(appeal::writes::respond), name = "public_appeal_respond",
        "/transcripts/{transcript_id}" => page(transcript::transcript), name = "transcript_page",
        "/support/track/{token}" => page(support::tracked_ticket), name = "support_ticket_page",
        "/support/track/{token}/reply" => post(support::writes::reply), name = "support_ticket_reply",
        "/support/{guild_id}/submit" => post(support::writes::submit), name = "support_submit",
        "/support/{guild_id}" => page(support::new_ticket), name = "support_page",
        "/verify/{guild_id}/{token}" => page(verification::verification), name = "verification_page",
        "/verify" => page(verification::verification_refused), name = "verification_refused_page",
        "/w/s/{guild_id}" => page(wrapped::server_wrapped), name = "server_wrapped_page",
        "/w/{token}" => page(wrapped::shared_wrapped), name = "shared_wrapped_page",
    }
}
