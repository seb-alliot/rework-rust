//! What goes through the wires of a graph: plain JSON, so that a run which waits is kept in
//! the database and goes on with what was true when it started. Either bot may read what the
//! other one kept: the names are those of `apps/bot/src/services/features/workflow/values.ts`.
use runique::prelude::serde_json::{Value, to_value};
use serde::{Deserialize, Serialize};

use base_writing::sent_values::number_in;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "Member", rename_all = "camelCase")]
pub struct MemberValue {
    pub id: String,
    pub tag: String,
    pub display_name: String,
    pub is_bot: bool,
    pub role_ids: Vec<String>,
    /// In milliseconds, as `joined_at`.
    pub account_created_at: Option<i64>,
    pub joined_at: Option<i64>,
    /// Unknown when absent, which counts as having one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_avatar: Option<bool>,
    // Absent for a member who left, and in what was kept before they existed: no, or none.
    /// The tag they wear, whatever server it comes from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_tag: Option<String>,
    /// Whether they wear the one of this server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_server_tag: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_booster: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_admin: Option<bool>,
    /// Without `@everyone`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_count: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "Role")]
pub struct RoleValue {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "Channel", rename_all = "camelCase")]
pub struct ChannelValue {
    pub id: String,
    pub name: String,
    pub category_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "Message", rename_all = "camelCase")]
pub struct MessageValue {
    pub id: String,
    pub content: String,
    pub channel_id: String,
    pub author_id: String,
    /// Absent when the trigger doesn't know it: counts as none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment_count: Option<i64>,
}

/// `value` as a `T`, when it says it is of `kind`.
fn read_as<'a, T: Deserialize<'a>>(value: &'a Value, kind: &str) -> Option<T> {
    if value["kind"] != kind {
        return None;
    }
    T::deserialize(value).ok()
}

impl MemberValue {
    pub fn read(value: &Value) -> Option<Self> {
        read_as(value, "Member")
    }
}

impl RoleValue {
    pub fn read(value: &Value) -> Option<Self> {
        read_as(value, "Role")
    }
}

impl ChannelValue {
    pub fn read(value: &Value) -> Option<Self> {
        read_as(value, "Channel")
    }
}

impl MessageValue {
    pub fn read(value: &Value) -> Option<Self> {
        read_as(value, "Message")
    }
}

/// One of the values above, or several, as they go through a wire.
pub fn written<T: Serialize>(value: &T) -> Value {
    to_value(value).unwrap_or_default()
}

/// A number as JavaScript keeps it: `3`, never `3.0`.
pub fn number(number: f64) -> Value {
    const LARGEST_WHOLE: f64 = 9_007_199_254_740_991.0;
    if number.fract() == 0.0 && number.abs() <= LARGEST_WHOLE {
        Value::from(number as i64)
    } else {
        Value::from(number)
    }
}

/// The only conversion the wires make: each value as who reads the message expects it.
pub fn as_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(on) => on.to_string(),
        Value::Number(number) => number.as_f64().map(written_number).unwrap_or_default(),
        Value::String(text) => text.clone(),
        Value::Array(list) => list.iter().map(as_text).collect::<Vec<_>>().join(", "),
        Value::Object(_) => name_of(value).to_string(),
    }
}

fn name_of(value: &Value) -> &str {
    let text = |key: &str| value[key].as_str().unwrap_or_default();
    match text("kind") {
        "Member" => match text("displayName") {
            "" => text("tag"),
            name => name,
        },
        "Role" | "Channel" => text("name"),
        "Message" => text("content"),
        _ => "",
    }
}

/// A number as JavaScript writes it: `1e+21` and `1e-7` past its limits, never `-0`.
pub fn written_number(number: f64) -> String {
    let size = number.abs();
    if size == 0.0 {
        "0".to_string()
    } else if size >= 1e21 {
        format!("{number:e}").replace('e', "e+")
    } else if size < 1e-6 {
        format!("{number:e}")
    } else {
        number.to_string()
    }
}

/// Zero for what isn't a number.
pub fn as_number(value: &Value) -> f64 {
    match value {
        Value::Bool(on) => f64::from(u8::from(*on)),
        Value::Number(number) => number.as_f64().unwrap_or_default(),
        Value::String(text) => number_in(text).unwrap_or_default(),
        Value::Null | Value::Array(_) | Value::Object(_) => 0.0,
    }
}

/// An empty list is false, unlike in JavaScript.
pub fn as_bool(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(on) => *on,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(list) => !list.is_empty(),
        Value::Object(_) => true,
    }
}

/// A value alone is a list of one.
pub fn as_list(value: &Value) -> Vec<Value> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(list) => list.clone(),
        alone => vec![alone.clone()],
    }
}

/// The whole days from `moment` to `now`, both in milliseconds; none when it isn't known.
pub fn days_since(moment: Option<i64>, now: i64) -> i64 {
    const DAY: i64 = 86_400_000;
    let moment = moment.filter(|moment| *moment != 0);
    moment.map_or(0, |moment| (now - moment).div_euclid(DAY))
}
