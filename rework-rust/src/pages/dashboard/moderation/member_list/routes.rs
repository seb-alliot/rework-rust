//! The addresses this crate answers, under `/dashboard/{guild_id}/members`.
use runique::prelude::*;

use super::{export_progression, members};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/members" => page(members), name = "server_members",
        "/dashboard/{guild_id}/members/progression.csv" => page(export_progression), name = "server_progression_export",
    }
}
