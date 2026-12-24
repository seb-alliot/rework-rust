//! Signing in with Discord. What the signed-in user reads about themselves is with
//! `guild_core::user`.
use base::auth::{former_session, views as auth};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/auth/discord/login" => get(auth::login), name = "discord_login",
        "/api/auth/discord/widget-login" => get(auth::widget_login), name = "discord_widget_login",
        "/api/auth/discord/callback" => get(auth::callback), name = "discord_callback",
        "/api/auth/session" => get(auth::current_session), name = "session",
        "/api/auth/logout" => post(auth::logout), name = "logout",
        "/api/auth/migrate" => post(former_session::migrate), name = "legacy_session",
    }
    .rate_limit(
        "/api/config",
        "config",
        get(auth::public_config),
        30,
        60,
        vec![],
    )
}
