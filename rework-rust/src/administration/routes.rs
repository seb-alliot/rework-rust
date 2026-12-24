//! The addresses this crate answers.
use runique::prelude::*;

use crate::{
    analytics,
    communication::{achievements, broadcast, broadcast_media, feature_pages},
    moderation::{accounts, banned_words, community_sites},
    servers::{self, activation_codes, self_hosted, whitelabel, wrapped},
    supervision::{audit_log, bot_errors, maintenance},
};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        // Listing the sites names their servers from Discord: the bot's.
        "/api/admin/sites/reports" => get(community_sites::read_reports), name = "reported_sites",
        "/api/admin/sites/reports/{report_id}" => patch(community_sites::decide_report), name = "reported_site",
        "/api/admin/sites/{site_id}/suspend" => post(community_sites::suspend), name = "admin_site_suspend",
        "/api/admin/sites/{site_id}/unsuspend" => post(community_sites::unsuspend), name = "admin_site_unsuspend",
        "/api/admin/sites/templates" => get(community_sites::read_reported_templates), name = "reported_site_templates",
        "/api/admin/sites/templates/{template_id}/hidden" => post(community_sites::hide_template), name = "site_template_hidden",
        "/api/admin/audit" => get(audit_log::read), name = "admin_audit_log",
        "/api/admin/audit/actions" => get(audit_log::read_actions), name = "admin_audit_log_actions",
        "/api/admin/errors" => get(bot_errors::read).delete(bot_errors::purge), name = "bot_errors",
        // The bot keeps in memory that it is closed for maintenance.
        "/api/admin/config" => get(maintenance::read).post(forward_to_bot), name = "bot_maintenance",
        "/api/admin/banned-words" => get(banned_words::read).post(banned_words::save), name = "global_banned_words",
        "/api/admin/banned-words/cleanup" => post(banned_words::clean_up), name = "global_banned_words_cleanup",
        "/api/admin/banned-words/{word_id}" => patch(banned_words::edit).delete(banned_words::remove), name = "global_banned_word",
        "/api/admin/broadcast/emojis" => get(broadcast::read_emojis), name = "broadcast_emojis",
        "/api/admin/broadcast/media" => get(broadcast::media::read).post(broadcast::media::add), name = "broadcast_pictures",
        "/api/admin/broadcast/media/{media_id}" => delete(broadcast::media::remove), name = "broadcast_picture",
        "/api/admin/broadcast/templates" => get(broadcast::templates::read).post(broadcast::templates::add), name = "broadcast_templates",
        "/api/admin/broadcast/templates/{template_id}" => delete(broadcast::templates::remove), name = "broadcast_template",
        // `broadcast/channels` and `broadcast/source`, which the bot answers, have
        // the shape of an announcement's address.
        "/api/admin/broadcast/{announcement_id}" => get(forward_to_bot).put(forward_to_bot).delete(broadcast::remove), name = "broadcast_announcement",
        "/api/admin/broadcast/{announcement_id}/deliveries" => get(broadcast::read_deliveries), name = "broadcast_deliveries",
        "/api/admin/broadcast/{announcement_id}/cancel" => post(broadcast::cancel), name = "broadcast_cancel",
        "/api/admin/admins" => get(accounts::read_admins).post(accounts::add_admin), name = "bot_admins",
        "/api/admin/admins/{user_id}" => delete(accounts::remove_admin), name = "bot_admin",
        // The bot keeps the blacklist in memory.
        "/api/admin/blacklist" => get(accounts::read_blacklist).post(forward_to_bot), name = "global_blacklist",
        // Listing who holds one and giving one show Discord's profiles.
        "/api/admin/achievements/grants/{achievement_id}/{user_id}" => delete(achievements::take_back), name = "manual_achievement_grant",
        "/api/admin/feature-pages" => get(feature_pages::read).post(feature_pages::add), name = "feature_pages",
        "/api/admin/feature-pages/import" => post(feature_pages::import), name = "feature_pages_import",
        "/api/admin/feature-pages/{page_id}" => put(feature_pages::edit).delete(feature_pages::remove), name = "feature_page",
        // Making a Wrapped and announcing it stay with the bot.
        "/api/admin/wrapped/status" => get(wrapped::read_status), name = "admin_wrapped_status",
        "/api/admin/wrapped/snapshot" => get(wrapped::read_snapshot), name = "admin_wrapped_snapshot",
        "/api/admin/wrapped/lock/{guild_id}" => put(wrapped::lock), name = "admin_wrapped_lock",
        "/api/admin/wrapped/guilds/{guild_id}" => delete(wrapped::purge), name = "admin_wrapped_of_server",
        "/api/admin/wrapped-announce/status" => get(wrapped::announcement::read_status), name = "admin_wrapped_announcements",
        "/api/admin/wrapped-announce/guilds/{guild_id}" => delete(wrapped::announcement::forget), name = "admin_wrapped_announcement",
        "/api/admin/gdpr/{user_id}/wrapped" => delete(wrapped::erasure::erase_member), name = "member_wrapped_erasure",
        "/api/admin/activation-codes" => get(activation_codes::read).post(activation_codes::add), name = "activation_codes",
        // What asks Discord or Stripe about a server stays with the bot.
        "/api/admin/guilds/{guild_id}/plan" => put(servers::billing::set_plan), name = "admin_server_plan",
        "/api/admin/guilds/{guild_id}/billing/detach" => post(servers::billing::detach), name = "admin_server_billing_detach",
        "/api/admin/guilds/{guild_id}/billing/trial-reset" => post(servers::billing::reset_trial), name = "admin_server_trial_reset",
        "/api/admin/guilds/{guild_id}/billing/gift" => post(servers::gift::give), name = "admin_server_gift",
        "/api/admin/guilds/{guild_id}/access/extend" => post(servers::access::extend), name = "admin_server_access",
        "/api/admin/guilds/{guild_id}/skip-onboarding" => post(servers::setup::skip), name = "admin_server_setup_skip",
        "/api/admin/guilds/{guild_id}/reset-server-template" => post(servers::setup::reopen_template), name = "admin_server_template_reset",
        "/api/admin/staff-servers/reconcile" => post(servers::staff_servers::reconcile), name = "staff_servers_reconcile",
        "/api/admin/analytics/funnel" => get(analytics::funnel::read), name = "admin_acquisition_funnel",
        "/api/admin/analytics/funnel/onboarding" => get(analytics::setup_funnel::read), name = "admin_setup_funnel",
        "/api/admin/analytics/revenue" => get(analytics::revenue::read), name = "admin_revenue",
        "/api/admin/analytics/revenue/cohorts" => get(analytics::cohorts::read), name = "admin_revenue_cohorts",
        "/api/admin/analytics/segments" => get(analytics::segments::read), name = "admin_server_segments",
        "/api/admin/analytics/modules" => get(analytics::module_conversion::read), name = "admin_module_conversion",
        "/api/admin/analytics/guilds" => get(analytics::servers::read), name = "admin_server_explorer",
        "/api/admin/analytics/risks" => get(analytics::risks::read), name = "admin_servers_at_risk",
        "/api/admin/analytics/export.csv" => get(analytics::csv_export::read), name = "admin_analytics_csv",
        "/api/admin/analytics/alerts" => get(analytics::alerts::read).post(analytics::alerts::save), name = "admin_alert_thresholds",
        "/api/admin/analytics/dashboard-usage" => get(analytics::dashboard_usage::read), name = "admin_dashboard_usage",
        "/api/admin/analytics/module-fleet" => get(analytics::module_fleet::read), name = "admin_module_fleet",
        "/api/admin/whitelabel" => get(whitelabel::read).post(whitelabel::add), name = "whitelabel_instances",
        "/api/admin/whitelabel/{instance_id}" => get(whitelabel::read_one).patch(whitelabel::edit).delete(whitelabel::remove), name = "whitelabel_instance",
        "/api/admin/instances" => get(self_hosted::read), name = "self_hosted_instances",
        "/api/admin/instances/{client_id}/ban" => post(self_hosted::ban), name = "self_hosted_ban",
        "/api/admin/instances/{client_id}/unban" => post(self_hosted::unban), name = "self_hosted_unban",
        "/api/admin/instances/{client_id}/authorize" => post(self_hosted::authorize), name = "self_hosted_authorize",
        "/api/admin/instances/{client_id}/revoke" => post(self_hosted::revoke), name = "self_hosted_revoke",
        "/api/public/feature-pages" => get(feature_pages::read_published), name = "published_feature_pages",
        "/api/public/broadcast-media/{token}" => get(broadcast_media::read), name = "broadcast_media",
    }
}
