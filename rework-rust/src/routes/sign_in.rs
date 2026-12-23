//! Signing in with Discord, and what the signed-in user reads about themselves.
use crate::{
    auth::{former_session, views as auth},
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
        "/api/auth/migrate" => post(former_session::migrate), name = "legacy_session",

        "/api/user/me" => get(user::me), name = "me",
        "/api/user/guilds" => get(user::guilds), name = "my_guilds",
        "/api/user/servers" => get(user::servers), name = "my_servers",
        "/api/user/wrapped/status" => get(wrapped::global_status), name = "wrapped_global_status",
        "/api/user/wrapped/guilds/{guild_id}/status" => get(wrapped::guild_status), name = "wrapped_status",

        "/api/user/me/birthdays/{guild_id}" => put(forward_to_bot).delete(birthdays::remove), name = "my_birthday",

        // Reporting and answering write to someone on Discord: the bot keeps them.
        "/api/feedback/mine" => get(feedback::read_mine), name = "my_feedback",
        "/api/feedback/{id}" => get(feedback::read_one), name = "feedback_report",
    }
    .rate_limit("/api/config", "config", get(auth::public_config), 30, 60, vec![])
}
