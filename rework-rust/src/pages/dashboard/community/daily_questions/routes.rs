//! The addresses this crate answers, under `/dashboard/{guild_id}/daily-questions`.
use runique::prelude::*;

use super::{
    daily_questions,
    writes::{act_on_question, change_series, create_series},
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/daily-questions" => page(daily_questions), name = "server_daily_questions",
        "/dashboard/{guild_id}/daily-questions/series/new" => post(create_series), name = "server_daily_questions_new_series",
        "/dashboard/{guild_id}/daily-questions/series/{series_id}/{deed}" => post(change_series), name = "server_daily_questions_series",
        "/dashboard/{guild_id}/daily-questions/questions/{question_id}/{deed}" => post(act_on_question), name = "server_daily_questions_question",
    }
}
