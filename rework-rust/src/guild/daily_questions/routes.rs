//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/daily-questions`.
use runique::prelude::*;

use super::{questions, read, series_changes};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/daily-questions" => get(read).post(series_changes::add), name = "daily_questions",
        "/api/dashboard/guilds/{guild_id}/daily-questions/{series_id}" => patch(series_changes::change).delete(series_changes::remove), name = "daily_question_series",
        "/api/dashboard/guilds/{guild_id}/daily-questions/{series_id}/questions" => post(questions::add), name = "daily_question_add",
        "/api/dashboard/guilds/{guild_id}/daily-questions/items/{question_id}/approve" => post(questions::approve), name = "daily_question_approve",
        "/api/dashboard/guilds/{guild_id}/daily-questions/items/{question_id}" => delete(questions::remove), name = "daily_question",
    }
}
