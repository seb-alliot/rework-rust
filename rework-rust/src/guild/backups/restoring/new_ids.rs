//! The identifiers a copy knows, with those the same roles and channels have now.
use std::collections::HashMap;

use runique::prelude::serde_json::{self, Error};

use crate::kotbo_settings::KotboSettings;

#[derive(Default)]
pub(super) struct NewIds(HashMap<String, String>);

impl NewIds {
    pub fn add(&mut self, saved: &str, now: &str) {
        self.0.insert(saved.to_string(), now.to_string());
    }

    pub fn get(&self, saved: &str) -> Option<&str> {
        self.0.get(saved).map(String::as_str)
    }

    /// The one it has now, its own when nothing took its place.
    pub fn now<'a>(&'a self, saved: &'a str) -> &'a str {
        self.get(saved).unwrap_or(saved)
    }

    /// The settings with the identifiers of now, in the texts too (`remapDiscordIds.ts`).
    pub fn written_in(&self, settings: KotboSettings) -> Result<KotboSettings, Error> {
        if self.0.iter().all(|(saved, now)| saved == now) {
            return Ok(settings);
        }
        let text = serde_json::to_string(&settings)?;
        serde_json::from_str(&self.replaced_in(&text))
    }

    /// Every number of 17 to 20 digits is taken for an identifier.
    fn replaced_in(&self, text: &str) -> String {
        const SHORTEST: usize = 17;
        const LONGEST: usize = 20;

        let mut written = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(start) = rest.find(|letter: char| letter.is_ascii_digit()) {
            let (before, from) = rest.split_at(start);
            written.push_str(before);
            let digits = from.bytes().take(LONGEST).take_while(u8::is_ascii_digit);
            let (number, after) = from.split_at(digits.count());
            let is_id = number.len() >= SHORTEST;
            written.push_str(if is_id { self.now(number) } else { number });
            rest = after;
        }
        written.push_str(rest);
        written
    }
}
