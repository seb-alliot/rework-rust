//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/backups`.
use runique::prelude::*;

use super::{copying, export, read, remove, restoring};
use base_bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/backups" => get(read).post(copying::create_sent), name = "backups",
        // `backups/import`, which the bot answers, has the shape of a backup's address.
        "/api/dashboard/guilds/{guild_id}/backups/{backup_id}" => delete(remove).post(forward_to_bot), name = "backup",
        "/api/dashboard/guilds/{guild_id}/backups/{backup_id}/restore" => post(restoring::start_sent), name = "backup_restore",
        "/api/dashboard/guilds/{guild_id}/backups/{backup_id}/export" => get(export::read), name = "backup_export",
    }
}
