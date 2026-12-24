//! The console of those who administer the bot. What none of its pages answers
//! is told there is nothing there, never handed to the Svelte dashboard.
use super::page;
use crate::pages::administration;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/admin" => page(administration::overview::overview), name = "administration_page",
        "/admin/activation" => page(administration::activation::activation), name = "administration_activation_page",
        "/admin/activity" => page(administration::activity::activity), name = "administration_activity_page",
        "/admin/audit" => page(administration::audit::audit), name = "administration_audit_page",
        "/admin/feedback" => page(administration::feedback::feedback), name = "administration_feedback_page",
        "/admin/instances" => page(administration::instances::instances), name = "administration_instances_page",
        "/admin/security" => page(administration::security::security), name = "administration_security_page",
        "/admin/servers" => page(administration::servers::servers), name = "administration_servers_page",
        "/admin/support-server" => page(administration::support_server::support_server), name = "administration_support_server_page",
        "/admin/whitelabel" => page(administration::whitelabel::whitelabel), name = "administration_whitelabel_page",
        "/admin/wrapped" => page(administration::wrapped::wrapped), name = "administration_wrapped_page",
        "/admin/achievements" => page(administration::achievements::achievements), name = "administration_achievements_page",
        "/admin/ai" => page(administration::ai_supervision::ai_supervision), name = "administration_ai_page",
        "/admin/analytics" => page(administration::analytics::analytics), name = "administration_analytics_page",
        "/admin/analytics/{view}" => page(administration::analytics::analytics_view), name = "administration_analytics_view_page",
        "/admin/billing" => page(administration::billing::billing), name = "administration_billing_page",
        "/admin/broadcast" => page(administration::broadcast::broadcast), name = "administration_broadcast_page",
        "/admin/config" => page(administration::configuration::configuration), name = "administration_configuration_page",
        "/admin/content" => page(administration::banned_words::banned_words), name = "administration_content_page",
        "/admin/feature-pages" => page(administration::feature_pages::feature_pages), name = "administration_feature_pages_page",
        "/admin/gdpr" => page(administration::gdpr_export::gdpr_export), name = "administration_gdpr_page",
        "/admin/linked-accounts" => page(administration::linked_accounts::linked_accounts), name = "administration_linked_accounts_page",
        "/admin/messages" => page(administration::message_search::message_search), name = "administration_messages_page",
        "/admin/performance" => page(administration::performance::performance), name = "administration_performance_page",
        "/admin/shards" => page(administration::shards::shards), name = "administration_shards_page",
        "/admin/sites" => page(administration::community_sites::community_sites), name = "administration_sites_page",
        "/admin/users" => page(administration::user_search::user_search), name = "administration_users_page",
        "/admin/servers/{guild_id}" => page(administration::server_sheet::server_sheet), name = "administration_server_page",
        "/admin/modules" => get(administration::not_found::former_modules), name = "administration_former_modules",
        "/admin/" => get(administration::not_found::not_found), name = "administration_home_with_slash",
        "/admin/{*path}" => get(administration::not_found::not_found), name = "administration_not_found",
    }
}
