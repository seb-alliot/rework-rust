use crate::{
    auth::views as auth,
    bot::{invite::invite, relay::forward_to_bot},
    branding::branding,
    frontend::{robots_txt, serve_browser_request},
    guild::{
        channels, language, message_logs, modules, onboarding, preferences, quests, settings,
        setup, state::state, timezone, update_channel,
    },
    health::{health_db, health_redis},
    notifications::{self, preferences as notification_preferences},
    pages::{components, dashboard, shop},
    telemetry, updates,
    user::{views as user, wrapped},
};
use runique::prelude::*;

/// The application's routes: each one named, so templates link to it with
/// `{% link "name" %}` instead of writing the path.
///
/// A route rewritten in Rust is declared here by its own path: it wins over
/// `/api/{*path}`, which hands the others to the TypeScript bot. Both write to the
/// same database.
/// The dashboard and the bot's pages come after them all (`frontend`).
pub fn routes() -> Routes {
    urlpatterns! {
        "/health/db" => get(health_db), name = "health_db",
        "/health/redis" => get(health_redis), name = "health_redis",

        "/api/branding" => get(branding), name = "branding",

        "/api/auth/discord/login" => get(auth::login), name = "discord_login",
        "/api/auth/discord/widget-login" => get(auth::widget_login), name = "discord_widget_login",
        "/api/auth/discord/callback" => get(auth::callback), name = "discord_callback",
        "/api/auth/session" => get(auth::current_session), name = "session",
        "/api/auth/logout" => post(auth::logout), name = "logout",
        // The former sign-in's tokens: the bot still knows how to read them.
        "/api/auth/migrate" => post(forward_to_bot), name = "legacy_session",

        "/api/user/me" => get(user::me), name = "me",
        "/api/user/guilds" => get(user::guilds), name = "my_guilds",
        "/api/user/servers" => get(user::servers), name = "my_servers",
        "/api/user/wrapped/guilds/{guild_id}/status" => get(wrapped::guild_status), name = "wrapped_status",

        "/api/dashboard/guilds/{guild_id}" => get(state), name = "guild",
        "/api/dashboard/guilds/{guild_id}/state" => get(state), name = "guild_state",
        "/api/dashboard/guilds/{guild_id}/onboarding/state" => get(onboarding::read).put(onboarding::write), name = "onboarding_state",
        "/api/dashboard/guilds/{guild_id}/onboarding/complete" => post(onboarding::complete), name = "onboarding_complete",

        "/api/dashboard/guilds/{guild_id}/language" => get(language::read).patch(language::write), name = "language",
        "/api/dashboard/guilds/{guild_id}/timezone" => get(timezone::read).patch(timezone::write), name = "timezone",
        "/api/dashboard/guilds/{guild_id}/channels" => get(channels::list), name = "channels",
        "/api/dashboard/guilds/{guild_id}/settings" => patch(settings::write).put(settings::write), name = "settings",

        // `modules/stats`, only read, has the shape of a module's address.
        "/api/dashboard/guilds/{guild_id}/modules/{module_id}" => put(modules::switch::write).get(forward_to_bot), name = "module",
        "/api/dashboard/guilds/{guild_id}/presets" => post(modules::presets::apply), name = "module_presets",

        "/api/dashboard/guilds/{guild_id}/message-logs" => delete(message_logs::remove_many), name = "message_logs",
        "/api/dashboard/guilds/{guild_id}/message-logs/search" => get(message_logs::read_found), name = "message_logs_search",
        "/api/dashboard/guilds/{guild_id}/message-logs/channels" => get(message_logs::read_channels), name = "message_logs_channels",
        "/api/dashboard/guilds/{guild_id}/message-logs/stats" => get(message_logs::read_state), name = "message_logs_stats",
        "/api/dashboard/guilds/{guild_id}/message-logs/config" => patch(message_logs::configure), name = "message_logs_config",
        "/api/dashboard/guilds/{guild_id}/message-logs/{message_log_id}" => delete(message_logs::remove), name = "message_log",

        "/api/dashboard/guilds/{guild_id}/quests" => get(quests::read).post(quests::write), name = "quests",
        "/api/dashboard/guilds/{guild_id}/quests/{quest_id}" => patch(quests::change).delete(quests::remove), name = "quest",

        "/api/dashboard/guilds/{guild_id}/patch-notes" => get(update_channel::read).put(update_channel::write), name = "update_channel",

        "/api/dashboard/guilds/{guild_id}/setup" => get(setup::setup_journey), name = "setup",
        "/api/dashboard/guilds/{guild_id}/user-settings" => get(preferences::read).put(preferences::write), name = "user_settings",

        "/api/dashboard/notifications" => get(notifications::list), name = "notifications",
        "/api/dashboard/notifications/read-all" => post(notifications::read_all), name = "read_notifications",
        "/api/dashboard/notifications/preferences" => get(notification_preferences::read).put(notification_preferences::write), name = "notification_preferences",
        "/api/dashboard/notifications/{id}" => patch(notifications::update).delete(notifications::remove), name = "notification",
        "/api/dashboard/updates" => get(updates::read), name = "updates",
        "/api/dashboard/updates/{update_id}/vote" => post(updates::vote), name = "update_vote",
        "/api/dashboard/updates/{update_id}/feedback" => post(updates::leave_feedback), name = "update_feedback",
        "/api/dashboard/telemetry" => post(telemetry::record), name = "telemetry",

        "/api/public/invite" => get(invite), name = "invite",

        // The pages written with Tera, in `templates/`.
        "/boutique/{guild_id}" => get(shop::shop_page), name = "shop",
        "/dashboard" => get(dashboard::first_server), name = "first_server",
        "/dashboard/{guild_id}" => get(dashboard::general::home::home), name = "server_home",
        "/dashboard/{guild_id}/notifications" => get(dashboard::general::notifications::notifications), name = "server_notifications",
        "/dashboard/{guild_id}/planning" => get(dashboard::staff::planning::planning), name = "server_planning",
        "/dashboard/{guild_id}/planning/{tab}" => get(dashboard::staff::planning::planning), name = "server_planning_tab",
        "/dashboard/{guild_id}/evaluations" => get(dashboard::staff::staff_evaluations::evaluations), name = "server_evaluations",
        "/dashboard/{guild_id}/activity" => get(dashboard::moderation::activity_log::activity_log), name = "server_activity",
        "/dashboard/{guild_id}/backups" => get(dashboard::configuration::server_backups::backups), name = "server_backups",
        "/dashboard/{guild_id}/fun" => get(dashboard::community::game_channels::fun), name = "server_fun",
        "/dashboard/{guild_id}/fun/{tab}" => get(dashboard::community::game_channels::fun), name = "server_fun_tab",
        "/dashboard/{guild_id}/birthdays" => get(dashboard::community::birthdays::birthdays), name = "server_birthdays",
        "/dashboard/{guild_id}/birthdays/{tab}" => get(dashboard::community::birthdays::birthdays), name = "server_birthdays_tab",
        "/dashboard/{guild_id}/economy" => get(dashboard::economy::server_economy::economy), name = "server_economy",
        "/dashboard/{guild_id}/economy/{tab}" => get(dashboard::economy::server_economy::economy), name = "server_economy_tab",
        "/dashboard/{guild_id}/events" => get(dashboard::moderation::server_events::events), name = "server_events",
        "/dashboard/{guild_id}/marketplace" => get(dashboard::economy::marketplace::marketplace), name = "server_marketplace",
        "/dashboard/{guild_id}/marketplace/{tab}" => get(dashboard::economy::marketplace::marketplace), name = "server_marketplace_tab",
        "/dashboard/{guild_id}/members" => get(dashboard::moderation::member_list::members), name = "server_members",
        "/dashboard/{guild_id}/members/progression.csv" => get(dashboard::moderation::member_list::export_progression), name = "server_progression_export",
        "/dashboard/{guild_id}/modules" => get(dashboard::configuration::modules::modules), name = "server_modules",
        "/dashboard/{guild_id}/channel-health" => get(dashboard::configuration::channel_health::channel_health), name = "server_channel_health",
        "/dashboard/{guild_id}/channel-health/{tab}" => get(dashboard::configuration::channel_health::channel_health), name = "server_channel_health_tab",
        "/dashboard/{guild_id}/network" => get(dashboard::integrations::server_network::network), name = "server_network",
        "/dashboard/{guild_id}/public-pages" => get(dashboard::configuration::public_pages::public_pages), name = "server_public_pages",
        "/dashboard/{guild_id}/management" => get(dashboard::configuration::management_center::management_center), name = "server_management",
        "/dashboard/{guild_id}/management/{section}" => get(dashboard::configuration::management_center::management_center), name = "server_management_section",
        "/dashboard/{guild_id}/pulse" => get(dashboard::general::server_pulse::pulse), name = "server_pulse",
        "/dashboard/{guild_id}/pulse/{tab}" => get(dashboard::general::server_pulse::pulse), name = "server_pulse_tab",
        "/dashboard/{guild_id}/security/filters/servers" => get(dashboard::security::server_filters::server_filters), name = "server_filters",
        "/dashboard/{guild_id}/setup" => get(dashboard::general::server_setup::setup), name = "server_setup",
        "/dashboard/{guild_id}/quests" => get(dashboard::economy::quests::quests), name = "server_quests",
        "/dashboard/{guild_id}/rpg" => get(dashboard::economy::rpg::rpg), name = "server_rpg",
        "/dashboard/{guild_id}/rpg/{tab}" => get(dashboard::economy::rpg::rpg), name = "server_rpg_tab",
        "/dashboard/{guild_id}/schedules" => get(dashboard::configuration::scheduled_tasks::schedules), name = "server_schedules",
        "/dashboard/{guild_id}/social-networks" => get(dashboard::communication::social_networks::social_networks), name = "server_social_networks",
        "/dashboard/{guild_id}/social-networks/{tab}" => get(dashboard::communication::social_networks::social_networks), name = "server_social_networks_tab",
        "/dashboard/{guild_id}/campaigns" => get(dashboard::communication::message_campaigns::campaigns), name = "server_campaigns",
        "/dashboard/{guild_id}/message-search" => get(dashboard::moderation::message_search::message_search), name = "server_message_search",
        "/dashboard/{guild_id}/message-search/{tab}" => get(dashboard::moderation::message_search::message_search), name = "server_message_search_tab",
        "/dashboard/{guild_id}/channel-links" => get(dashboard::integrations::linked_channels::linked_channels), name = "server_channel_links",
        "/dashboard/{guild_id}/command-access" => get(dashboard::configuration::command_access::command_access), name = "server_command_access",
        "/dashboard/{guild_id}/logs" => get(dashboard::moderation::discord_logs::discord_logs), name = "server_logs",
        "/dashboard/{guild_id}/logs/{tab}" => get(dashboard::moderation::discord_logs::discord_logs), name = "server_logs_tab",
        "/dashboard/{guild_id}/lotteries" => get(dashboard::economy::lotteries::lotteries), name = "server_lotteries",
        "/dashboard/{guild_id}/seasons" => get(dashboard::leveling::seasons::seasons), name = "server_seasons",
        "/dashboard/{guild_id}/staff-server" => get(dashboard::integrations::staff_servers::staff_server), name = "server_staff_server",
        "/dashboard/{guild_id}/webhooks" => get(dashboard::integrations::outgoing_webhooks::webhooks), name = "server_webhooks",
        "/dashboard/{guild_id}/ticket-reviews" => get(dashboard::general::ticket_reviews::ticket_reviews), name = "server_ticket_reviews",
        "/dashboard/{guild_id}/tournaments" => get(dashboard::community::tournaments::tournaments), name = "server_tournaments",
        "/dashboard/{guild_id}/tournaments/studio" => get(dashboard::community::tournaments::studio_format), name = "server_tournaments_studio",
        "/dashboard/{guild_id}/updates" => get(dashboard::general::kotbo_updates::updates), name = "server_updates",
        "/dev/components" => get(components::components_page), name = "components",

        // Only the bot knows its Discord gateway.
        "/health" => get(forward_to_bot), name = "health",
        "/health/discord" => get(forward_to_bot), name = "health_discord",

        "/api/{*path}" => any(forward_to_bot), name = "bot_api",

        "/" => get(serve_browser_request), name = "dashboard",
        "/{*path}" => get(serve_browser_request), name = "dashboard_page",
        "/.well-known/{*path}" => get(forward_to_bot), name = "bot_well_known",
        "/robots.txt" => get(robots_txt), name = "robots",
    }
    .rate_limit("/api/config", "config", get(auth::public_config), 30, 60, vec![])
}
