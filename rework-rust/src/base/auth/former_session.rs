//! `POST /api/auth/migrate`: opens a session for a browser that still holds
//! the token of the former sign-in, until the date set in
//! `AUTH_LEGACY_BEARER_UNTIL`.
use runique::prelude::serde_json::{Value, json};
use runique::{
    axum::http::{HeaderMap, header},
    prelude::*,
    translation::t,
};

use super::{cookies::session_cookie, session::open_session};
use crate::{
    common::{
        security::json_web_token,
        web::{
            request::is_from_dashboard,
            response::{json_error, set_cookies},
            sent_values::date_in,
        },
    },
    discord::requests::oauth::{Tokens, User},
    settings::{SETTINGS, text},
};

/// How long the Discord token of a former session without an end is trusted.
const USUAL_SECONDS: i64 = 3600;

/// Whether the former tokens are still taken: the date is in milliseconds or
/// written out.
fn is_open() -> bool {
    let Some(end) = text("AUTH_LEGACY_BEARER_UNTIL") else {
        return false;
    };
    let end = if end.bytes().all(|byte| byte.is_ascii_digit()) {
        end.parse().ok()
    } else {
        date_in(&end).map(|date| date.and_utc().timestamp_millis())
    };
    end.is_some_and(|end| Utc::now().timestamp_millis() < end)
}

/// The member a former token names, with their Discord token.
fn member_in(token: &str) -> Option<(User, Tokens)> {
    if SETTINGS.jwt_secret.is_empty() {
        return None;
    }
    let claims = json_web_token::read(&SETTINGS.jwt_secret, token)?;
    let said = |name: &str| {
        let said = claims.get(name).and_then(Value::as_str);
        said.filter(|said| !said.is_empty()).map(str::to_string)
    };
    let user = User {
        id: said("userId")?,
        username: said("username")?,
        avatar: said("avatar"),
    };
    let seconds = claims
        .get("exp")
        .and_then(Value::as_f64)
        .map_or(USUAL_SECONDS, |end| end as i64 - Utc::now().timestamp());
    Some((
        user,
        Tokens::without_renewal(said("discordToken")?, seconds),
    ))
}

pub async fn migrate(Extension(engine): Extension<AEngine>, headers: HeaderMap) -> Response {
    let refused = |status, why: &str| json_error(status, &t(why));
    if !is_from_dashboard(&headers) {
        return refused(StatusCode::FORBIDDEN, "api.forbidden_origin");
    }
    if !is_open() {
        return refused(StatusCode::GONE, "api.former_sessions_closed");
    }
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    let Some(token) = token else {
        return refused(StatusCode::UNAUTHORIZED, "api.former_session_missing");
    };
    let invalid = || refused(StatusCode::UNAUTHORIZED, "api.former_session_invalid");
    let Some((user, tokens)) = member_in(token) else {
        return invalid();
    };

    match open_session(&engine, user, &tokens).await {
        Ok(id) => {
            let mut response = Json(json!({ "success": true })).into_response();
            set_cookies(&mut response, &[session_cookie(&id)]);
            response
        }
        Err(error) => {
            tracing::error!(%error, "ancienne session non reprise");
            invalid()
        }
    }
}
