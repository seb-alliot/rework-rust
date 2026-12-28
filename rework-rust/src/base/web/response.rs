//! The answers several routes give.
use reqwest::Url;
use runique::translation::t;
use runique::{axum::http, prelude::*};
use sea_orm::SqlErr;

use base_bot::presence;
use base_discord::DiscordError;

#[derive(Serialize)]
struct Refusal<'a> {
    error: &'a str,
}

pub fn json_error(status: StatusCode, message: &str) -> Response {
    (status, Json(Refusal { error: message })).into_response()
}

/// `value` as JSON text, to be sent by `json_text` and kept.
pub fn written(value: &impl Serialize) -> Result<String, Failure> {
    Ok(serde_json::to_string(value)?)
}

/// Answers a JSON text already written.
pub fn json_text(text: String) -> Response {
    let kind = (http::header::CONTENT_TYPE, "application/json");
    ([kind], text).into_response()
}

#[derive(Serialize)]
struct MissingSettings<'a> {
    error: &'a str,
    missing: &'a [&'a str],
}

pub fn missing_settings_response(missing: &[&str]) -> Response {
    let why = MissingSettings {
        error: &t("api.discord_misconfigured"),
        missing,
    };
    (StatusCode::INTERNAL_SERVER_ERROR, Json(why)).into_response()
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

/// What kept a route from answering.
pub enum Failure {
    Db(DbErr),
    Discord(DiscordError),
    /// The request isn't allowed or isn't right: the status, and the JSON that
    /// says why.
    Refused(StatusCode, serde_json::Value),
}

impl Failure {
    /// `why`, unless the bot is the cause: a 502 is what a page gives when it couldn't
    /// read what it needs, and a silent bot then says more than its own words.
    pub fn refused(status: StatusCode, why: &str) -> Self {
        Self::refused_with(status, why, None)
    }

    /// The same with the `code` that names the refusal, if any, for the scripts of the
    /// page: `static/js/shared/server/api_answers.js`.
    pub fn refused_with(status: StatusCode, why: &str, code: Option<&str>) -> Self {
        let mut said = if status == StatusCode::BAD_GATEWAY && presence::is_silent() {
            serde_json::json!({ "error": presence::why_refused() })
        } else {
            serde_json::json!({ "error": why })
        };
        if let Some(code) = code {
            said["code"] = code.into();
        }
        Self::Refused(status, said)
    }

    /// What names the refusal, if anything.
    pub fn code(&self) -> Option<&str> {
        match self {
            Self::Refused(_, said) => said.get("code")?.as_str(),
            _ => None,
        }
    }
}

/// What a write the database turned down for one of its own rules answers: the
/// row is already there, or another one still needs it.
pub fn refused_by_rule(error: DbErr) -> Failure {
    let (why, code) = match error.sql_err() {
        Some(SqlErr::UniqueConstraintViolation(_)) => ("api.already_exists", "duplicate"),
        Some(SqlErr::ForeignKeyConstraintViolation(_)) => {
            ("api.still_used", "constraint_violation")
        }
        _ => return Failure::Db(error),
    };
    let why = serde_json::json!({ "error": t(why), "code": code });
    Failure::Refused(StatusCode::CONFLICT, why)
}

impl From<DbErr> for Failure {
    fn from(error: DbErr) -> Self {
        Self::Db(error)
    }
}

impl From<serde_json::Error> for Failure {
    fn from(error: serde_json::Error) -> Self {
        Self::Db(DbErr::Json(error.to_string()))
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
                json_error(StatusCode::INTERNAL_SERVER_ERROR, &t("api.internal"))
            }
            Self::Discord(cause) => {
                tracing::error!(error = %cause, "Discord indisponible");
                json_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    &t("api.discord_unavailable"),
                )
            }
            Self::Refused(status, why) => (status, Json(why)).into_response(),
        }
    }
}
