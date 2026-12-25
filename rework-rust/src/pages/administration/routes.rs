//! The addresses this crate answers.
use runique::prelude::*;

use crate::{
    analytics::{self, dashboard_use::activity, income::billing},
    communication::{achievements, broadcast, feature_pages, feedback},
    layout::not_found,
    moderation::{
        banned_words, community_sites, gdpr_export, linked_accounts, message_search, security,
        user_search,
    },
    overview,
    servers::{
        activation, instances, server_list, server_sheet, support_server, whitelabel, wrapped,
    },
    supervision::{ai_supervision, audit, configuration, performance, shards},
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/admin" => page(overview::overview), name = "administration_page",
        "/admin/activation" => page(activation::activation), name = "administration_activation_page",
        "/admin/activity" => page(activity::activity), name = "administration_activity_page",
        "/admin/audit" => page(audit::audit), name = "administration_audit_page",
        "/admin/feedback" => page(feedback::feedback), name = "administration_feedback_page",
        "/admin/instances" => page(instances::instances), name = "administration_instances_page",
        "/admin/security" => page(security::security), name = "administration_security_page",
        "/admin/servers" => page(server_list::servers), name = "administration_servers_page",
        "/admin/support-server" => page(support_server::support_server), name = "administration_support_server_page",
        "/admin/whitelabel" => page(whitelabel::whitelabel), name = "administration_whitelabel_page",
        "/admin/wrapped" => page(wrapped::wrapped), name = "administration_wrapped_page",
        "/admin/achievements" => page(achievements::achievements), name = "administration_achievements_page",
        "/admin/ai" => page(ai_supervision::ai_supervision), name = "administration_ai_page",
        "/admin/analytics" => page(analytics::analytics), name = "administration_analytics_page",
        "/admin/analytics/{view}" => page(analytics::analytics_view), name = "administration_analytics_view_page",
        "/admin/billing" => page(billing::billing), name = "administration_billing_page",
        "/admin/broadcast" => page(broadcast::broadcast), name = "administration_broadcast_page",
        "/admin/config" => page(configuration::configuration), name = "administration_configuration_page",
        "/admin/content" => page(banned_words::banned_words), name = "administration_content_page",
        "/admin/feature-pages" => page(feature_pages::feature_pages), name = "administration_feature_pages_page",
        "/admin/gdpr" => page(gdpr_export::gdpr_export), name = "administration_gdpr_page",
        "/admin/linked-accounts" => page(linked_accounts::linked_accounts), name = "administration_linked_accounts_page",
        "/admin/messages" => page(message_search::message_search), name = "administration_messages_page",
        "/admin/performance" => page(performance::performance), name = "administration_performance_page",
        "/admin/shards" => page(shards::shards), name = "administration_shards_page",
        "/admin/sites" => page(community_sites::community_sites), name = "administration_sites_page",
        "/admin/users" => page(user_search::user_search), name = "administration_users_page",
        "/admin/servers/{guild_id}" => page(server_sheet::server_sheet), name = "administration_server_page",
        "/admin/modules" => get(not_found::former_modules), name = "administration_former_modules",
        "/admin/" => get(not_found::not_found), name = "administration_home_with_slash",
        "/admin/{*path}" => get(not_found::not_found), name = "administration_not_found",
    }
}
