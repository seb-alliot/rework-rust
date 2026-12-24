//! The addresses this crate answers.
use runique::prelude::*;

use super::{creation, public_quiz, reading, registrations, statistics, tournament};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/events" => get(reading::read).post(creation::create), name = "events",
        // Changing or removing an event follows on Discord: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/events/{event_id}" => get(reading::read_one).patch(forward_to_bot).delete(forward_to_bot), name = "event",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/stats" => get(statistics::read), name = "event_stats",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/registrations" => get(registrations::read), name = "event_registrations",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/registrations/{user_id}" => delete(registrations::remove), name = "event_registration",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament" => get(tournament::read), name = "event_tournament",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament/generate" => post(tournament::generate), name = "event_tournament_generate",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament/reset" => post(tournament::reset), name = "event_tournament_reset",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament/swap" => post(tournament::swap), name = "event_tournament_swap",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament/matches/{stage}/{round}/{position}" => put(tournament::report).delete(tournament::clear), name = "event_tournament_match",
        "/api/public/guilds/{guild_id}/tournaments/{event_id}" => get(tournament::public_page::read), name = "public_tournament",
        // Answering a question stays with the bot.
        "/api/public/guilds/{guild_id}/quizzes/{event_id}" => get(public_quiz::read), name = "public_quiz",
    }
}
