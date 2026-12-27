//! How the message of arrival looks: its card, the other texts it is drawn from and its
//! buttons. The bot refuses what it can't show.
use std::collections::BTreeSet;

use runique::prelude::serde_json::{Map, Value, json};
use runique::prelude::*;

use super::{ArrivalMessage, row_field};

/// The other texts: `welcomeExtra_{row}_text`.
const TEXTS: &str = "welcomeExtra";

/// The buttons: `welcomeButton_{row}_label`, `_url` and `_emoji`.
const BUTTONS: &str = "welcomeButton";

const COLOR: &str = "welcomeCardColor";

impl ArrivalMessage {
    /// What the bot reads. `sent`: everything the form holds, for the rows.
    pub fn whole_body(&self, sent: &StrMap) -> Map<String, Value> {
        let mut body = self.body();
        // Only sent with a background of its own: the one kept comes back with it.
        if let Some(color) = sent.get(COLOR) {
            body.insert(COLOR.to_string(), json!(color));
        }
        let texts: Vec<&str> = rows(sent, TEXTS)
            .iter()
            .map(|at| row_field(sent, TEXTS, at, "text"))
            .filter(|text| !text.is_empty())
            .collect();
        body.insert("welcomeExtraMessages".to_string(), json!(texts));
        let buttons: Vec<Value> = rows(sent, BUTTONS)
            .iter()
            .map(|at| {
                let part = |name: &str| row_field(sent, BUTTONS, at, name);
                json!({ "label": part("label"), "url": part("url"), "emoji": part("emoji") })
            })
            .collect();
        body.insert("welcomeButtons".to_string(), json!(buttons));
        body
    }
}

/// The rows named `name`, as they were shown: those kept (`0`), then those added
/// (`new1`), numbered by `repeated_rows.js`.
fn rows(sent: &StrMap, name: &str) -> Vec<String> {
    let numbers: BTreeSet<(bool, u32)> = sent
        .keys()
        .filter_map(|field| {
            let (at, _) = field
                .strip_prefix(name)?
                .strip_prefix('_')?
                .split_once('_')?;
            let added = at.strip_prefix("new");
            Some((added.is_some(), added.unwrap_or(at).parse().ok()?))
        })
        .collect();
    let named = |(is_added, at): (bool, u32)| {
        if is_added {
            format!("new{at}")
        } else {
            format!("{at}")
        }
    };
    numbers.into_iter().map(named).collect()
}
