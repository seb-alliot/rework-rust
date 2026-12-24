//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/tournaments`.
use runique::prelude::*;

use super::{drafts, history, listing, sheet};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/tournaments" => get(listing::read).post(drafts::create), name = "tournaments",
        // Changing a tournament redraws its message on Discord: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}" => get(sheet::read).patch(forward_to_bot).delete(drafts::remove), name = "tournament",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/history" => get(history::read), name = "tournament_history",
    }
}
