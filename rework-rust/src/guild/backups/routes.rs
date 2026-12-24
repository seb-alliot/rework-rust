//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/backups`.
use runique::prelude::*;

use super::{export, read, remove};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/backups" => get(read).post(forward_to_bot), name = "backups",
        // `backups/import`, which the bot answers, has the shape of a backup's address.
        "/api/dashboard/guilds/{guild_id}/backups/{backup_id}" => delete(remove).post(forward_to_bot), name = "backup",
        "/api/dashboard/guilds/{guild_id}/backups/{backup_id}/export" => get(export::read), name = "backup_export",
    }
}
