//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/starboard`.
use runique::prelude::*;

use crate::{
    board::board_messages,
    configuration::changes,
    showing::{gallery, overview},
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/starboard" => get(overview::read).patch(changes::save), name = "starboard",
        "/api/dashboard/guilds/{guild_id}/starboard/entries" => get(gallery::read), name = "starboard_entries",
        "/api/dashboard/guilds/{guild_id}/starboard/entries/{entry_id}/{deed}" => post(board_messages::change), name = "starboard_entry",
    }
}
