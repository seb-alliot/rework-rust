//! The addresses this crate answers, under `/dashboard/{guild_id}/evaluations`.
use runique::prelude::*;

use super::{evaluations, generate};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/evaluations" => page(evaluations), name = "server_evaluations",
        "/dashboard/{guild_id}/evaluations/generate" => post(generate), name = "server_evaluations_generate",
    }
}
