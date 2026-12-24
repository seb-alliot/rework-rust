//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/starboard`.
use runique::prelude::*;

use super::{gallery, overview};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        // Saving the settings rewrites the messages on Discord: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/starboard" => get(overview::read).patch(forward_to_bot), name = "starboard",
        "/api/dashboard/guilds/{guild_id}/starboard/entries" => get(gallery::read), name = "starboard_entries",
    }
}
