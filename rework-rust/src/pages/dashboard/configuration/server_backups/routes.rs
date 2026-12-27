//! The addresses this crate answers, under `/dashboard/{guild_id}/backups`.
use runique::prelude::*;

use super::{
    backups,
    restoring::restore_preview,
    writes::{change_backup, create_backup, import_backup},
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/backups" => page(backups).post(create_backup), name = "server_backups",
        "/dashboard/{guild_id}/backups/import" => post(import_backup), name = "server_backup_import",
        "/dashboard/{guild_id}/backups/{backup_id}/restore-preview" => page(restore_preview), name = "server_backup_restore_preview",
        "/dashboard/{guild_id}/backups/{backup_id}/{change}" => post(change_backup), name = "server_backup_change",
    }
}
