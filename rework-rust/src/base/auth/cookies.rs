//! The cookies Kotbo reads and writes itself. The session's is Runique's.
use runique::{axum::http, prelude::is_dev};

/// Where a visitor of the website came from, set by the bot.
pub const ATTRIBUTION_COOKIE: &str = "kotbo_attr";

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

/// Keeps `value` in the browser for that long.
pub fn build_cookie(name: &str, value: &str, seconds: u32) -> String {
    let secure = if is_dev() { "" } else { "; Secure" };
    let value = runique::urlencoding::encode(value);
    format!("{name}={value}; Path=/; HttpOnly{secure}; SameSite=Lax; Max-Age={seconds}")
}
