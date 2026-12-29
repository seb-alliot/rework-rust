//! The addresses this crate answers.
use runique::prelude::*;

use super::{admin_lock, ban_appeals, regulation};
use crate::{
    given_sanctions::{deleted_sanctions, sent_changes},
    repeat_offences::table_changes,
    written_reports::{evidence_access, evidence_files, sent_reports},
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/regulation/publish" => post(regulation::publication::send), name = "regulation_publication",
        "/api/dashboard/guilds/{guild_id}/regulation/articles" => post(regulation::article_changes::add), name = "regulation_articles",
        "/api/dashboard/guilds/{guild_id}/regulation/articles/reorder" => patch(regulation::article_changes::reorder), name = "regulation_articles_order",
        "/api/dashboard/guilds/{guild_id}/regulation/articles/{article_id}" => patch(regulation::article_changes::change).delete(regulation::article_changes::remove), name = "regulation_article",
        "/api/dashboard/guilds/{guild_id}/appeals" => get(ban_appeals::read), name = "appeals",
        "/api/dashboard/guilds/{guild_id}/appeals/config" => get(ban_appeals::read_settings).put(ban_appeals::staff_changes::write_settings), name = "appeals_config",
        "/api/dashboard/guilds/{guild_id}/appeals/blacklist" => get(ban_appeals::read_blacklist), name = "appeals_blacklist",
        "/api/dashboard/guilds/{guild_id}/appeals/moderator-stats" => get(ban_appeals::read_moderators), name = "appeals_moderators",
        "/api/dashboard/guilds/{guild_id}/appeals/blacklist/{user_id}" => delete(ban_appeals::staff_changes::allow_again), name = "appeals_blacklist_entry",
        "/api/dashboard/guilds/{guild_id}/appeals/{appeal_id}/items/{item_id}" => post(ban_appeals::staff_changes::send_item), name = "appeal_item",
        "/api/dashboard/guilds/{guild_id}/appeals/{appeal_id}/decide" => post(ban_appeals::staff_changes::send_decision), name = "appeal_decision",
        "/api/dashboard/guilds/{guild_id}/appeals/{appeal_id}/request-info" => post(ban_appeals::staff_changes::send_question), name = "appeal_question",
        "/api/dashboard/guilds/{guild_id}/appeals/{appeal_id}" => get(ban_appeals::read_one), name = "appeal",
        "/api/dashboard/guilds/{guild_id}/admin-lock" => get(admin_lock::read), name = "admin_lock",
        "/api/dashboard/guilds/{guild_id}/admin-lock/{request_id}" => get(admin_lock::read_one), name = "admin_lock_request",
        "/api/dashboard/guilds/{guild_id}/admin-lock/{request_id}/decide" => post(admin_lock::decision::send), name = "admin_lock_decision",
        "/api/dashboard/guilds/{guild_id}/sanctions/deleted" => get(deleted_sanctions::read), name = "sanctions_deleted",
        "/api/dashboard/guilds/{guild_id}/sanctions/deleted/{deletion_id}/restore" => post(sent_changes::send_restoration), name = "sanction_restoration",
        "/api/dashboard/guilds/{guild_id}/sanctions/tables" => put(table_changes::send), name = "sanction_tables",
        "/api/dashboard/guilds/{guild_id}/sanctions/bulk" => post(sent_changes::send_bulk), name = "sanctions_bulk",
        "/api/dashboard/guilds/{guild_id}/sanctions/import" => post(sent_changes::send_import), name = "sanctions_import",
        "/api/dashboard/guilds/{guild_id}/sanctions/reports" => post(sent_reports::send), name = "sanction_reports",
        "/api/dashboard/guilds/{guild_id}/sanctions/reports/{report_id}" => patch(sent_reports::send_changes), name = "sanction_report",
        "/api/dashboard/guilds/{guild_id}/sanctions/{sanction_id}" => delete(sent_changes::send_removal), name = "sanction",
        "/api/dashboard/guilds/{guild_id}/sanctions/evidence-files" => post(evidence_files::add), name = "sanction_evidence_files",
        "/api/dashboard/guilds/{guild_id}/sanctions/evidence-files/{file_id}/signed-url" => get(evidence_files::read_link), name = "sanction_evidence_link",
        "/api/dashboard/guilds/{guild_id}/sanctions/evidence-files/{file_id}" => delete(evidence_files::remove), name = "sanction_evidence_file",
        "/api/public/sanction-evidence/{file_id}" => get(evidence_files::serve), name = "signed_sanction_evidence",
        "/api/public/sanction-evidence/{file_id}/access" => get(evidence_access::read), name = "sanction_evidence_access",
        "/api/public/appeal/{guild_id}" => get(ban_appeals::of_members::read), name = "public_appeals",
        "/api/public/appeal/{guild_id}/submit" => post(ban_appeals::of_members::send), name = "public_appeal_sent",
        "/api/public/appeal/{guild_id}/info-response" => post(ban_appeals::of_members::send_answer), name = "public_appeal_answer",
    }
}
