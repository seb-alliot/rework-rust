//! The addresses this crate answers.
use runique::prelude::*;

use super::{
    changes, closing, creation, public_quiz, publication, quiz_answers, quiz_steps, reading,
    registrations, statistics, tournament,
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/events" => get(reading::read).post(creation::create), name = "events",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}" => get(reading::read_one).patch(changes::save).delete(closing::remove), name = "event",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/publish" => post(publication::publish), name = "event_publication",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/next" => post(quiz_steps::next), name = "event_next_question",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/prev" => post(quiz_steps::previous), name = "event_previous_question",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/finish" => post(closing::finish), name = "event_end",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/stats" => get(statistics::read), name = "event_stats",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/registrations" => get(registrations::read), name = "event_registrations",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/registrations/{user_id}" => delete(registrations::remove), name = "event_registration",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament" => get(tournament::read), name = "event_tournament",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament/generate" => post(tournament::generate), name = "event_tournament_generate",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament/reset" => post(tournament::reset), name = "event_tournament_reset",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament/swap" => post(tournament::swap), name = "event_tournament_swap",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament/matches/{stage}/{round}/{position}" => put(tournament::report).delete(tournament::clear), name = "event_tournament_match",
        "/api/public/guilds/{guild_id}/tournaments/{event_id}" => get(tournament::public_page::read), name = "public_tournament",
        "/api/public/guilds/{guild_id}/quizzes/{event_id}" => get(public_quiz::read), name = "public_quiz",
        "/api/public/guilds/{guild_id}/quizzes/{event_id}/answer" => post(quiz_answers::answer), name = "public_quiz_answer",
    }
}
