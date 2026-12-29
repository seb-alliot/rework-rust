//! The cookies of the session, and those of a sign-in under way.
use runique::{axum::http, prelude::is_dev};

use super::session::TTL_SECONDS;

/// Production, where the cookie needs HTTPS.
const COOKIE: &str = "__Host-kotbo_session";

const DEV_COOKIE: &str = "kotbo_session";

pub const STATE_COOKIE: &str = "kotbo_oauth_state";

pub const VERIFIER_COOKIE: &str = "kotbo_oauth_verifier";

pub const RETURN_COOKIE: &str = "kotbo_oauth_return_to";

/// Where a visitor of the website came from, set by the bot.
pub const ATTRIBUTION_COOKIE: &str = "kotbo_attr";

/// Five minutes to sign in on Discord.
const OAUTH_SECONDS: u32 = 300;

/// The value of the cookie `name`, as sent, read in the headers.
pub fn cookie_value<'h>(headers: &'h http::HeaderMap, name: &str) -> Option<&'h str> {
    headers
        .get_all(http::header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(found, _)| *found == name)
        .map(|(_, value)| value)
        .filter(|value| !value.is_empty())
}

/// The session id a request carries, under either name.
pub fn session_id_of(headers: &http::HeaderMap) -> Option<&str> {
    cookie_value(headers, COOKIE).or_else(|| cookie_value(headers, DEV_COOKIE))
}

pub fn session_cookie(id: &str) -> String {
    let (name, secure) = if is_dev() {
        (DEV_COOKIE, "")
    } else {
        (COOKIE, "; Secure")
    };
    format!("{name}={id}; Path=/; HttpOnly{secure}; SameSite=Lax; Max-Age={TTL_SECONDS}")
}

pub fn expired_session_cookies() -> [String; 2] {
    [
        format!("{COOKIE}=; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=0"),
        format!("{DEV_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0"),
    ]
}

/// Keeps `value` while the member signs in on Discord.
pub fn oauth_cookie(name: &str, value: &str) -> String {
    build_cookie(name, value, OAUTH_SECONDS)
}

pub fn expired_oauth_cookies() -> Vec<String> {
    [STATE_COOKIE, VERIFIER_COOKIE, RETURN_COOKIE]
        .map(|name| build_cookie(name, "", 0))
        .into()
}

/// Keeps `value` in the browser for that long.
pub fn build_cookie(name: &str, value: &str, seconds: u32) -> String {
    let secure = if is_dev() { "" } else { "; Secure" };
    let value = runique::urlencoding::encode(value);
    format!("{name}={value}; Path=/; HttpOnly{secure}; SameSite=Lax; Max-Age={seconds}")
}
