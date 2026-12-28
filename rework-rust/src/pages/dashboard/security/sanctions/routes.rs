//! The addresses this crate answers, under `/dashboard/{guild_id}/security/sanctions`.
use runique::prelude::*;

use super::{
    add_file, allow_again, change_picked, create_report, decide_appeal, decide_approval,
    decide_item, find_messages, find_transcripts, import, remove, remove_file, restore, sanctions,
    save_settings, switch_ban_notice, transcribe_messages, update_report,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/security/sanctions" => page(sanctions), name = "server_sanctions",
        "/dashboard/{guild_id}/security/sanctions/bulk/{change}" => post(change_picked), name = "server_sanctions_bulk_change",
        "/dashboard/{guild_id}/security/sanctions/import" => post(import), name = "server_sanctions_import",
        "/dashboard/{guild_id}/security/sanctions/ban-notice" => post(switch_ban_notice), name = "server_sanctions_ban_notice",
        "/dashboard/{guild_id}/security/sanctions/list/{sanction_id}/remove" => post(remove), name = "server_sanctions_removal",
        "/dashboard/{guild_id}/security/sanctions/list/{sanction_id}/report" => post(create_report), name = "server_sanctions_new_report",
        "/dashboard/{guild_id}/security/sanctions/reports/{report_id}" => post(update_report), name = "server_sanctions_report",
        "/dashboard/{guild_id}/security/sanctions/deleted/{deletion_id}/restore" => post(restore), name = "server_sanctions_restore",
        "/dashboard/{guild_id}/security/sanctions/evidence/transcripts" => get(find_transcripts), name = "server_sanctions_evidence_transcripts",
        "/dashboard/{guild_id}/security/sanctions/evidence/messages" => get(find_messages).post(transcribe_messages), name = "server_sanctions_evidence_messages",
        "/dashboard/{guild_id}/security/sanctions/evidence/files" => post(add_file), name = "server_sanctions_evidence_files",
        "/dashboard/{guild_id}/security/sanctions/evidence/files/{file_id}/remove" => post(remove_file), name = "server_sanctions_evidence_file_removal",
        "/dashboard/{guild_id}/security/sanctions/blacklist/{user_id}/remove" => post(allow_again), name = "server_sanctions_blacklisted",
        "/dashboard/{guild_id}/security/sanctions/appeals/{appeal_id}/{step}" => post(decide_appeal), name = "server_sanctions_appeal",
        "/dashboard/{guild_id}/security/sanctions/appeals/{appeal_id}/items/{item_id}" => post(decide_item), name = "server_sanctions_appeal_item_decision",
        "/dashboard/{guild_id}/security/sanctions/admin-approval/{request_id}" => post(decide_approval), name = "server_sanctions_approval",
        "/dashboard/{guild_id}/security/sanctions/{tab}" => page(sanctions).post(save_settings), name = "server_sanctions_tab",
    }
}
