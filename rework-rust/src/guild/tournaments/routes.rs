//! The addresses this crate answers.
use runique::prelude::*;

use super::{
    changes, drafts, entrants, history, listing, own_record, public_page, results, running, sheet,
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/tournaments" => get(listing::read).post(drafts::create), name = "tournaments",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}" => get(sheet::read).patch(changes::save).delete(running::remove), name = "tournament",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/history" => get(history::read), name = "tournament_history",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/publish" => post(running::publish), name = "tournament_publication",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/start" => post(running::start), name = "tournament_start",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/reopen" => post(running::reopen), name = "tournament_reopening",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/cancel" => post(running::cancel), name = "tournament_cancellation",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/entrants" => post(entrants::add), name = "tournament_entrants",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/entrants/bulk" => post(entrants::add_several), name = "tournament_entrants_bulk",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/entrants/order" => put(entrants::order), name = "tournament_entrants_order",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/entrants/{entrant_id}" => patch(entrants::change).delete(entrants::remove), name = "tournament_entrant",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/entrants/{entrant_id}/withdrawn" => put(entrants::withdraw), name = "tournament_entrant_withdrawal",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/entrants/{entrant_id}/members" => post(entrants::add_player), name = "tournament_team_players",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/entrants/{entrant_id}/members/{user_id}" => delete(entrants::remove_player), name = "tournament_team_player",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/results/{phase}/{stage}/{round}/{position}" => put(results::enter_result).delete(results::clear), name = "tournament_result",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/schedule/{phase}/{stage}/{round}/{position}" => put(results::set_schedule), name = "tournament_schedule",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/history/{change_id}/undo" => post(results::undo), name = "tournament_history_undo",
        "/api/user/me/tournaments" => get(own_record::read), name = "my_tournaments",
        // `/tournaments/{event_id}` is the tournament of an event.
        "/api/public/guilds/{guild_id}/brackets/{tournament_id}" => get(public_page::read), name = "public_bracket",
    }
}
