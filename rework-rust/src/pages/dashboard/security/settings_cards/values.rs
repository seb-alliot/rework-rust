//! What a field reads in the configuration.
use runique::prelude::serde_json::{Map, Value};

/// A config of the bot kept whole: the pages read its fields by their name, as
/// the Svelte pages do.
pub type Config = Map<String, Value>;

pub fn is_on(config: &Config, name: &str) -> bool {
    config.get(name).and_then(Value::as_bool).unwrap_or(false)
}

pub fn whole_number_in(config: &Config, name: &str) -> Option<i64> {
    config.get(name).and_then(Value::as_i64)
}

pub fn setting_text(config: &Config, name: &str) -> String {
    config
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

pub fn listed(config: &Config, name: &str) -> Vec<String> {
    config
        .get(name)
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}
