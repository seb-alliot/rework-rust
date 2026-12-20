//! The answers several routes give.
use reqwest::Url;
use runique::{axum::http, prelude::*};

use crate::discord::DiscordError;

pub fn json_error(status: StatusCode, message: &str) -> Response {
    (status, Json(serde_json::json!({ "error": message }))).into_response()
}

pub fn missing_settings_response(missing: &[&str]) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(serde_json::json!({
            "error": "Configuration Discord invalide côté serveur.",
            "missing": missing,
        })),
    )
        .into_response()
}

pub fn redirect_with_cookies(url: &str, cookies: &[String]) -> Response {
    // `Url` encodes what a header can't hold, an accent in a path for one.
    let Some(location) = Url::parse(url)
        .ok()
        .and_then(|url| http::HeaderValue::from_str(url.as_str()).ok())
    else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let mut response = StatusCode::FOUND.into_response();
    response
        .headers_mut()
        .insert(http::header::LOCATION, location);
    set_cookies(&mut response, cookies);
    response
}

pub fn set_cookies(response: &mut Response, cookies: &[String]) {
    for cookie in cookies {
        if let Ok(cookie) = http::HeaderValue::from_str(cookie) {
            response
                .headers_mut()
                .append(http::header::SET_COOKIE, cookie);
        }
    }
}

/// What kept a route from answering: what it knows is missing, not wrong.
pub enum Failure {
    Db(DbErr),
    Discord(DiscordError),
}

impl From<DbErr> for Failure {
    fn from(error: DbErr) -> Self {
        Self::Db(error)
    }
}

impl From<DiscordError> for Failure {
    fn from(error: DiscordError) -> Self {
        Self::Discord(error)
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        match self {
            Self::Db(cause) => {
                tracing::error!(error = %cause, "lecture de la base impossible");
                json_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Une erreur interne est survenue",
                )
            }
            Self::Discord(cause) => {
                tracing::error!(error = %cause, "Discord indisponible");
                json_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Discord est momentanément indisponible.",
                )
            }
        }
    }
}
