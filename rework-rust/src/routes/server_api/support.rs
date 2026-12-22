//! `/api/dashboard/guilds/{guild_id}/tickets`: the support of the server.
use crate::{
    bot::relay::forward_to_bot,
    guild::tickets::{blacklist, macros, settings, statistics, transcripts},
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/tickets/macros" => get(macros::read).post(macros::add), name = "ticket_macros",
        "/api/dashboard/guilds/{guild_id}/tickets/macros/{macro_id}" => patch(macros::change).delete(macros::remove), name = "ticket_macro",
        // Saving the settings rebuilds the panel on Discord: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/tickets/config" => get(settings::read).patch(forward_to_bot), name = "ticket_settings",
        "/api/dashboard/guilds/{guild_id}/tickets/stats" => get(statistics::read), name = "ticket_statistics",
        "/api/dashboard/guilds/{guild_id}/tickets/transcripts/{transcript_id}" => delete(transcripts::remove).get(forward_to_bot), name = "ticket_transcript",
        "/api/dashboard/guilds/{guild_id}/tickets/blacklist/{user_id}" => delete(blacklist::remove), name = "ticket_blacklist_entry",
    }
}
