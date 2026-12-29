//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::{found_ids, scan, taking_over};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/migration" => get(scan::read), name = "bot_migration",
        "/api/dashboard/guilds/{guild_id}/migration/apply" => post(taking_over::apply), name = "bot_migration_apply",
        "/api/dashboard/guilds/{guild_id}/migration/inspect" => post(found_ids::inspect), name = "bot_migration_inspect",
        "/api/dashboard/guilds/{guild_id}/migration/assign" => post(found_ids::assign), name = "bot_migration_assign",
    }
}
