//! The older addresses of the dashboard's pages, sent to where they now are.
use crate::pages::dashboard;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/absences" => get(dashboard::old_addresses::moved), name = "server_moved_absences",
        "/dashboard/{guild_id}/meetings" => get(dashboard::old_addresses::moved), name = "server_moved_meetings",
        "/dashboard/{guild_id}/server-template" => get(dashboard::old_addresses::moved), name = "server_moved_server_template",
        "/dashboard/{guild_id}/satisfaction" => get(dashboard::old_addresses::moved), name = "server_moved_satisfaction",
        "/dashboard/{guild_id}/predictions" => get(dashboard::old_addresses::moved), name = "server_moved_predictions",
        "/dashboard/{guild_id}/widget" => get(dashboard::old_addresses::moved), name = "server_moved_widget",
        "/dashboard/{guild_id}/transcripts-list" => get(dashboard::old_addresses::moved), name = "server_moved_transcripts_list",
        "/dashboard/{guild_id}/inbox" => get(dashboard::old_addresses::moved), name = "server_moved_inbox",
        "/dashboard/{guild_id}/inbox/{*rest}" => get(dashboard::old_addresses::moved), name = "server_moved_inbox_rest",
        "/dashboard/{guild_id}/onboarding" => get(dashboard::old_addresses::moved), name = "server_moved_onboarding",
        "/dashboard/{guild_id}/automod" => get(dashboard::old_addresses::moved), name = "server_moved_automod",
        "/dashboard/{guild_id}/automod/{*rest}" => get(dashboard::old_addresses::moved), name = "server_moved_automod_rest",
        "/dashboard/{guild_id}/raid-protection" => get(dashboard::old_addresses::moved), name = "server_moved_raid_protection",
        "/dashboard/{guild_id}/raid-protection/{*rest}" => get(dashboard::old_addresses::moved), name = "server_moved_raid_protection_rest",
        "/dashboard/{guild_id}/security-audit" => get(dashboard::old_addresses::moved), name = "server_moved_security_audit",
        "/dashboard/{guild_id}/security-audit/{*rest}" => get(dashboard::old_addresses::moved), name = "server_moved_security_audit_rest",
        "/dashboard/{guild_id}/double-accounts" => get(dashboard::old_addresses::moved), name = "server_moved_double_accounts",
        "/dashboard/{guild_id}/double-accounts/{*rest}" => get(dashboard::old_addresses::moved), name = "server_moved_double_accounts_rest",
        "/dashboard/{guild_id}/detections" => get(dashboard::old_addresses::moved), name = "server_moved_detections",
        "/dashboard/{guild_id}/detections/{*rest}" => get(dashboard::old_addresses::moved), name = "server_moved_detections_rest",
        "/dashboard/{guild_id}/nickname-moderation" => get(dashboard::old_addresses::moved), name = "server_moved_nickname_moderation",
        "/dashboard/{guild_id}/nickname-moderation/{*rest}" => get(dashboard::old_addresses::moved), name = "server_moved_nickname_moderation_rest",
        "/dashboard/{guild_id}/sanctions" => get(dashboard::old_addresses::moved), name = "server_moved_sanctions",
        "/dashboard/{guild_id}/sanctions/{*rest}" => get(dashboard::old_addresses::moved), name = "server_moved_sanctions_rest",
        "/dashboard/{guild_id}/appeals" => get(dashboard::old_addresses::moved), name = "server_moved_appeals",
        "/dashboard/{guild_id}/appeals/{*rest}" => get(dashboard::old_addresses::moved), name = "server_moved_appeals_rest",
        "/dashboard/{guild_id}/admin-lock" => get(dashboard::old_addresses::moved), name = "server_moved_admin_lock",
        "/dashboard/{guild_id}/admin-lock/{*rest}" => get(dashboard::old_addresses::moved), name = "server_moved_admin_lock_rest",
        "/dashboard/{guild_id}/security/verification" => get(dashboard::old_addresses::moved), name = "server_moved_security_verification",
        "/dashboard/{guild_id}/security/verification/{*rest}" => get(dashboard::old_addresses::moved), name = "server_moved_security_verification_rest",
        "/dashboard/{guild_id}/security/filters/ai" => get(dashboard::old_addresses::moved), name = "server_moved_security_filters_ai",
        "/dashboard/{guild_id}/security/filters/ai/{*rest}" => get(dashboard::old_addresses::moved), name = "server_moved_security_filters_ai_rest",
        "/dashboard/{guild_id}/module-settings/{module}" => get(dashboard::old_addresses::module_settings), name = "server_module_settings",
    }
}
