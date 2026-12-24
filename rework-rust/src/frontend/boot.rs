//! Who is signed in, written in the dashboard's page: it opens without asking
//! `/api/auth/session` and `/api/user/me` first.
use runique::{axum::http::HeaderMap, prelude::*};

use base::auth::session::session_of;
use guild_core::user::access::is_bot_admin;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SignedInUser {
    id: String,
    username: String,
    avatar: Option<String>,
    is_bot_admin: bool,
}

#[derive(Serialize)]
struct Boot {
    authenticated: bool,
    user: Option<SignedInUser>,
}

/// The JSON for `<script type="application/json" id="kotbo-boot">`. `null` when
/// the session can't be read now: the dashboard then asks as before. `<`, `>`
/// and `&` are escaped, so a username can't close the tag.
pub async fn boot_json(engine: &AEngine, headers: &HeaderMap) -> String {
    let boot = read_boot(engine, headers).await;
    serde_json::to_string(&boot)
        .unwrap_or_else(|_| "null".to_string())
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
}

async fn read_boot(engine: &AEngine, headers: &HeaderMap) -> Option<Boot> {
    let Some(session) = session_of(Some(engine), headers).await.ok()? else {
        return Some(Boot {
            authenticated: false,
            user: None,
        });
    };
    let is_bot_admin = is_bot_admin(&engine.db, &session.user_id).await.ok()?;
    Some(Boot {
        authenticated: true,
        user: Some(SignedInUser {
            id: session.user_id,
            username: session.username,
            avatar: session.avatar,
            is_bot_admin,
        }),
    })
}
