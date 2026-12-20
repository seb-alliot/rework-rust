use crate::{
    auth::views as auth,
    bot::{invite::invite, relay::forward_to_bot},
    branding::branding,
    frontend::robots_txt,
    guild::{channels, language, onboarding, preferences, settings, setup, state::state, timezone},
    health::{health_db, health_redis},
    notifications::{self, preferences as notification_preferences},
    telemetry,
    user::{views as user, wrapped},
};
use runique::prelude::*;

/// The application's routes: each one named, so templates link to it with
/// `{% link "name" %}` instead of writing the path.
///
/// A route rewritten in Rust is declared here by its own path: it wins over
/// `/api/{*path}`, which hands the others to the TypeScript bot. The bot keeps
/// its own database: what it writes isn't seen by the routes declared here.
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

        "/api/dashboard/guilds/{guild_id}/setup" => get(setup::setup_journey), name = "setup",
        "/api/dashboard/guilds/{guild_id}/user-settings" => get(preferences::read).put(preferences::write), name = "user_settings",

        "/api/dashboard/notifications" => get(notifications::list), name = "notifications",
        "/api/dashboard/notifications/read-all" => post(notifications::read_all), name = "read_notifications",
        "/api/dashboard/notifications/preferences" => get(notification_preferences::read).put(notification_preferences::write), name = "notification_preferences",
        "/api/dashboard/notifications/{id}" => patch(notifications::update).delete(notifications::remove), name = "notification",
        "/api/dashboard/telemetry" => post(telemetry::record), name = "telemetry",

        "/api/public/invite" => get(invite), name = "invite",

        // Only the bot knows its Discord gateway.
        "/health" => get(forward_to_bot), name = "health",
        "/health/discord" => get(forward_to_bot), name = "health_discord",

        "/api/{*path}" => any(forward_to_bot), name = "bot_api",
        "/.well-known/{*path}" => get(forward_to_bot), name = "bot_well_known",
        "/robots.txt" => get(robots_txt), name = "robots",
    }
    .rate_limit("/api/config", "config", get(auth::public_config), 30, 60, vec![])
}
