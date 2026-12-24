//! The events a webhook may receive (`outgoingWebhookEvents.ts`): their names are
//! a promise made to other services.
use runique::prelude::{
    LazyLock,
    serde_json::{self, Value},
};

use base::common::writing::format::strings_in;

/// Listens to every event, those added later too.
const EVERY_EVENT: &str = "*";
/// What the "Test" button sends, never published by a server.
pub const PING: &str = "webhook.ping";
/// The version of the format, sent with each event.
pub const API_VERSION: &str = "2026-10-01";

/// Each event with its `type`, its `category`, its `description` and a `sample`.
pub static CATALOG: LazyLock<Vec<Value>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("events.json")).expect("events.json is valid")
});

/// The known events of the list `sent`, each once, in the catalog's order.
pub fn chosen(sent: Option<&Value>) -> Vec<String> {
    let wanted: Vec<&str> = sent.into_iter().flat_map(strings_in).collect();
    if wanted.contains(&EVERY_EVENT) {
        return vec![EVERY_EVENT.to_string()];
    }
    CATALOG
        .iter()
        .filter_map(|event| event["type"].as_str())
        .filter(|name| wanted.contains(name))
        .map(str::to_string)
        .collect()
}
