//! The addresses this crate answers, under `/dashboard/{guild_id}/migration`.
use runique::prelude::*;

use super::{apply_proposals, assign_ids, migration, show_found_ids};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/migration" => page(migration), name = "server_migration",
        "/dashboard/{guild_id}/migration/apply" => post(apply_proposals), name = "server_migration_apply",
        "/dashboard/{guild_id}/migration/found" => post(show_found_ids), name = "server_migration_found",
        "/dashboard/{guild_id}/migration/assign" => post(assign_ids), name = "server_migration_assign",
    }
}
