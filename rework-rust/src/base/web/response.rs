//! The answers several routes give.
use reqwest::Url;
use runique::{axum::http, prelude::*, sea_orm::SqlErr, translation::t};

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
#[derive(Debug)]
pub enum Failure {
    Db(DbErr),
    Discord(DiscordError),
    /// The request isn't allowed or isn't right: the status, and the JSON that
    /// says why.
    Refused(StatusCode, serde_json::Value),
}

impl Failure {
    /// What was sent isn't right, for the reason `key` names in the texts.
    pub fn wrong(key: &str) -> Self {
        Self::because(StatusCode::BAD_REQUEST, key)
    }

    /// The same, `why` being written already.
    pub fn wrong_saying(why: &str) -> Self {
        Self::refused(StatusCode::BAD_REQUEST, why)
    }

    /// What is asked for doesn't exist, or not for them.
    pub fn unknown(key: &str) -> Self {
        Self::because(StatusCode::NOT_FOUND, key)
    }

    /// The reason `key` names in the texts.
    pub fn because(status: StatusCode, key: &str) -> Self {
        Self::refused(status, &t(key))
    }

    /// `why`, unless the bot is the cause: a 502 is what a page gives when it couldn't
    /// read what it needs, and a silent bot then says more than its own words.
    pub fn refused(status: StatusCode, why: &str) -> Self {
        Self::refused_with(status, why, None)
    }

    /// The same with the `code` that names the refusal, if any, for the scripts of the
    /// page: `static/shared/server/api_answers.js`.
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

    /// The refusal the pages know as `code`: its text is `dashboard.api_err_{code}`,
    /// each `{name}` of `params` replaced by its value.
    pub fn named(status: StatusCode, code: &str, params: &[(&str, &str)]) -> Self {
        let text = t(&format!("dashboard.api_err_{code}")).into_owned();
        let why = params.iter().fold(text, |text, (name, value)| {
            text.replace(&format!("{{{name}}}"), value)
        });
        let mut refusal = Self::refused_with(status, &why, Some(code));
        if !params.is_empty()
            && let Self::Refused(_, said) = &mut refusal
        {
            said["params"] = params
                .iter()
                .map(|(name, value)| ((*name).to_string(), (*value).into()))
                .collect::<serde_json::Map<_, _>>()
                .into();
        }
        refusal
    }

    /// What the refusal tells, for an answer that goes on without what was refused;
    /// `None` when the cause is ours: it is only logged.
    pub fn said(self) -> Option<String> {
        let told = match self {
            Self::Discord(cause) => refused_by_discord(&cause),
            Self::Db(cause) => {
                tracing::error!(error = %cause, "base indisponible");
                return None;
            }
            refused @ Self::Refused(..) => refused,
        };
        match told {
            Self::Refused(_, said) => said["error"].as_str().map(str::to_string),
            _ => None,
        }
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
            Self::Discord(cause) => refused_by_discord(&cause).into_response(),
            Self::Refused(status, why) => (status, Json(why)).into_response(),
        }
    }
}

/// What a route answers when Discord turned it down: a right the bot lacks, a
/// channel or a message that is gone, a message it can't take. The codes are those
/// of the bot's `classifyFailure`, whose texts the pages know.
fn refused_by_discord(cause: &DiscordError) -> Failure {
    let (status, why, code) = match cause {
        DiscordError::Refused(400) => (
            StatusCode::BAD_REQUEST,
            "dashboard.api_err_fail_discord_invalid_payload",
            "discord_invalid_payload",
        ),
        DiscordError::Refused(403) => (
            StatusCode::FORBIDDEN,
            "dashboard.api_err_fail_missing_permissions",
            "missing_permissions",
        ),
        DiscordError::Refused(404) => (
            StatusCode::NOT_FOUND,
            "dashboard.api_err_fail_discord_unknown_resource",
            "discord_unknown_resource",
        ),
        DiscordError::Refused(429) => (
            StatusCode::TOO_MANY_REQUESTS,
            "dashboard.api_err_fail_discord_rate_limited",
            "discord_rate_limited",
        ),
        DiscordError::Refused(_) | DiscordError::Unavailable(_) => {
            tracing::error!(error = %cause, "Discord indisponible");
            let why = serde_json::json!({ "error": t("api.discord_unavailable") });
            return Failure::Refused(StatusCode::SERVICE_UNAVAILABLE, why);
        }
    };
    tracing::warn!(error = %cause, code, "Discord a refusé une demande");
    Failure::refused_with(status, &t(why), Some(code))
}

/// `{ "ok": true }`, for a write that has nothing else to tell.
pub fn done() -> Response {
    Json(serde_json::json!({ "ok": true })).into_response()
}

/// `value` under its only `name`.
pub fn answer_of(name: &str, value: impl Serialize) -> Response {
    Json(std::collections::BTreeMap::from([(name, value)])).into_response()
}

/// `{ "success": true }`, for the writes whose scripts read that name.
pub fn succeeded() -> Response {
    Json(serde_json::json!({ "success": true })).into_response()
}
