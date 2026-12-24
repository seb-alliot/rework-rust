//! The addresses this crate answers.
use runique::prelude::*;

use super::{admin_lock, ban_appeals, regulation};
use crate::{given_sanctions::deleted_sanctions, written_reports::evidence_files};

pub fn routes() -> Routes {
    urlpatterns! {
        // `POST …/regulation/publish` writes on Discord: it isn't here, and goes to the bot.
        "/api/dashboard/guilds/{guild_id}/regulation/articles" => post(regulation::article_changes::add), name = "regulation_articles",
        "/api/dashboard/guilds/{guild_id}/regulation/articles/reorder" => patch(regulation::article_changes::reorder), name = "regulation_articles_order",
        "/api/dashboard/guilds/{guild_id}/regulation/articles/{article_id}" => patch(regulation::article_changes::change).delete(regulation::article_changes::remove), name = "regulation_article",
        "/api/dashboard/guilds/{guild_id}/appeals" => get(ban_appeals::read), name = "appeals",
        "/api/dashboard/guilds/{guild_id}/appeals/config" => get(ban_appeals::read_settings), name = "appeals_config",
        "/api/dashboard/guilds/{guild_id}/appeals/blacklist" => get(ban_appeals::read_blacklist), name = "appeals_blacklist",
        "/api/dashboard/guilds/{guild_id}/appeals/moderator-stats" => get(ban_appeals::read_moderators), name = "appeals_moderators",
        "/api/dashboard/guilds/{guild_id}/appeals/{appeal_id}" => get(ban_appeals::read_one), name = "appeal",
        "/api/dashboard/guilds/{guild_id}/admin-lock" => get(admin_lock::read), name = "admin_lock",
        "/api/dashboard/guilds/{guild_id}/admin-lock/{request_id}" => get(admin_lock::read_one), name = "admin_lock_request",
        "/api/dashboard/guilds/{guild_id}/sanctions/deleted" => get(deleted_sanctions::read), name = "sanctions_deleted",
        "/api/dashboard/guilds/{guild_id}/sanctions/evidence-files" => post(evidence_files::add), name = "sanction_evidence_files",
        "/api/dashboard/guilds/{guild_id}/sanctions/evidence-files/{file_id}/signed-url" => get(evidence_files::read_link), name = "sanction_evidence_link",
        "/api/dashboard/guilds/{guild_id}/sanctions/evidence-files/{file_id}" => delete(evidence_files::remove), name = "sanction_evidence_file",
        "/api/public/sanction-evidence/{file_id}" => get(evidence_files::serve), name = "signed_sanction_evidence",
    }
}
