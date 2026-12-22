//! Signing in with Discord, and what the signed-in user reads about themselves.
use crate::{
    administration::community_sites,
    auth::views as auth,
    bot::relay::forward_to_bot,
    user::{birthdays, feedback, views as user, wrapped},
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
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
        "/api/user/wrapped/status" => get(wrapped::global_status), name = "wrapped_global_status",
        "/api/user/wrapped/guilds/{guild_id}/status" => get(wrapped::guild_status), name = "wrapped_status",

        "/api/user/me/birthdays/{guild_id}" => put(forward_to_bot).delete(birthdays::remove), name = "my_birthday",

        // Reporting and answering write to someone on Discord: the bot keeps them.
        "/api/feedback/mine" => get(feedback::read_mine), name = "my_feedback",
        "/api/feedback/{id}" => get(feedback::read_one), name = "feedback_report",
        "/api/admin/feedback" => get(feedback::read_all), name = "all_feedback",
        // Listing the sites and suspending one stay with the bot.
        "/api/admin/sites/reports" => get(community_sites::read_reports), name = "reported_sites",
        "/api/admin/sites/reports/{report_id}" => patch(community_sites::decide_report), name = "reported_site",
        "/api/admin/sites/templates" => get(community_sites::read_reported_templates), name = "reported_site_templates",
        "/api/admin/sites/templates/{template_id}/hidden" => post(community_sites::hide_template), name = "site_template_hidden",
    }
    .rate_limit("/api/config", "config", get(auth::public_config), 30, 60, vec![])
}
