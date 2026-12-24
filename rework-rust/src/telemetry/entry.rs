//! What the browser sends, checked against `sanitizeTelemetryEntry` of
//! `packages/contracts`: a text it makes up never reaches the database.
use runique::prelude::serde_json::Value;

use base::common::writing::format::is_discord_id;

const EVENTS: [&str; 17] = [
    "page_view",
    "page_time",
    "page_exit",
    "tab_view",
    "save",
    "save_error",
    "api_error",
    "blocked",
    "api_latency",
    "route_load",
    "web_vital",
    "js_error",
    "session_start",
    "session_env",
    "palette",
    "unsaved_prompt",
    "micro_feedback",
];

const MAX_COUNT: i64 = 10_000;
/// An hour, in milliseconds: past that, the tab was forgotten.
const MAX_VALUE: i64 = 3_600_000;
const MAX_PAGE: usize = 120;
const MAX_TAB: usize = 40;
const MAX_TOKEN: usize = 48;
/// So many digits in a row are the identifier of a member or a channel.
const IDENTIFIER: usize = 15;

/// What a counter counts.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Key {
    /// Empty outside a server.
    pub guild_id: String,
    pub page: String,
    pub tab: String,
    pub feature: String,
    pub event: &'static str,
    pub dimension: String,
}

pub struct Entry {
    pub key: Key,
    pub count: i64,
    pub value_sum: i64,
}

impl Entry {
    /// `None` for anything out of the contract: better lose a counter.
    pub fn read(raw: &Value) -> Option<Self> {
        let event = raw.get("event")?.as_str()?;
        let event = EVENTS.into_iter().find(|known| *known == event)?;
        let guild_id = match raw.get("guildId") {
            None | Some(Value::Null) => "",
            Some(id) => id.as_str()?,
        };
        if !guild_id.is_empty() && !is_discord_id(guild_id) {
            return None;
        }
        let page = raw.get("page")?.as_str().filter(|page| is_page(page))?;
        let count = number(raw.get("count"), MAX_COUNT, 1);
        if count == 0 {
            return None;
        }
        Some(Self {
            key: Key {
                guild_id: guild_id.to_string(),
                page: page.to_string(),
                tab: token(raw.get("tab"), MAX_TAB)?,
                feature: token(raw.get("feature"), MAX_TOKEN)?,
                event,
                dimension: token(raw.get("dimension"), MAX_TOKEN)?,
            },
            count,
            value_sum: number(raw.get("valueSum"), MAX_VALUE * count, 0),
        })
    }
}

/// A path of the dashboard, its identifiers replaced by `:id`.
fn is_page(page: &str) -> bool {
    page.starts_with('/')
        && page.len() <= MAX_PAGE
        && page
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/:._-".contains(c))
        && !page
            .split(|c: char| !c.is_ascii_digit())
            .any(|digits| digits.len() >= IDENTIFIER)
}

/// A short word, empty when it is missing.
fn token(value: Option<&Value>, max: usize) -> Option<String> {
    let text = match value {
        None | Some(Value::Null) => "",
        Some(value) => value.as_str()?,
    };
    let is_valid = text.len() <= max
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_:.-".contains(c));
    is_valid.then(|| text.to_string())
}

/// Between 0 and `max`; `missing` for what isn't a number.
fn number(value: Option<&Value>, max: i64, missing: i64) -> i64 {
    value
        .and_then(Value::as_f64)
        .map_or(missing, |number| number.round() as i64)
        .clamp(0, max)
}
