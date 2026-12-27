//! How the settings of the protection read what they are sent, as the bot does.
use runique::prelude::{
    HashSet,
    serde_json::{Map, Value},
};

use base_writing::format::{is_discord_id, strings_in};

/// The longest sanction a filter gives by itself, in minutes: a year.
const LONGEST_SANCTION: f64 = 525_600.0;

/// The number in `value`, written as one or as a text, without its decimals.
/// None for what is empty.
fn number(value: &Value) -> Option<f64> {
    let number = match value {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => text.trim().parse().ok()?,
        _ => return None,
    };
    number.is_finite().then(|| number.floor())
}

/// The settings sent; none when it isn't an object.
pub fn fields_of(sent: Value) -> Map<String, Value> {
    match sent {
        Value::Object(fields) => fields,
        _ => Map::new(),
    }
}

/// Changes the setting `name` of `settings` when it is sent.
pub fn change(settings: &mut Map<String, Value>, name: &str, read: impl FnOnce(&Value) -> Value) {
    if let Some(value) = settings.get_mut(name) {
        *value = read(value);
    }
}

/// One of `known`, else `usual`.
pub fn known_or_usual(value: &Value, known: &[&str], usual: &str) -> Value {
    let known = value.as_str().filter(|value| known.contains(value));
    known.unwrap_or(usual).into()
}

/// The length of a sanction in minutes; null when it doesn't end.
pub fn sanction_length(value: &Value) -> Value {
    let minutes = number(value).filter(|minutes| *minutes > 0.0);
    minutes
        .map(|minutes| minutes.min(LONGEST_SANCTION) as i64)
        .into()
}

/// Changes the number `name` between `least` and `most`; what isn't one isn't
/// changed.
pub fn clamp(settings: &mut Map<String, Value>, name: &str, least: f64, most: f64) {
    let Some(value) = settings.get_mut(name) else {
        return;
    };
    if let Some(number) = number(value) {
        *value = (number.clamp(least, most) as i64).into();
    } else {
        settings.remove(name);
    }
}

/// The Discord ids of a list, each once.
pub fn ids(value: &Value) -> Value {
    let mut seen = HashSet::new();
    let ids = strings_in(value).map(str::trim);
    ids.filter(|id| is_discord_id(id) && seen.insert(*id))
        .collect()
}
