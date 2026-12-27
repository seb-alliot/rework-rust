//! The addresses this crate answers, under `/dashboard/{guild_id}/members`.
use runique::prelude::*;

use super::{
    bulk_role::change_role, comparison::compare, export_progression, members, suggestions::suggest,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/members" => page(members), name = "server_members",
        "/dashboard/{guild_id}/members/progression.csv" => page(export_progression), name = "server_progression_export",
        "/dashboard/{guild_id}/members/suggestions" => get(suggest), name = "server_members_suggestions",
        "/dashboard/{guild_id}/members/comparison" => get(compare), name = "server_members_comparison",
        "/dashboard/{guild_id}/members/roles/{deed}" => post(change_role), name = "server_members_role",
    }
}
