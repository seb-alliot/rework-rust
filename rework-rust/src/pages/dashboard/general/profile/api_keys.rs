//! The keys the staff member made for their own tools.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{dates::day_or_dash, saved::ApiKey};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// The only right a key can hold.
const RECRUITMENT: &str = "recruitment:forms";

/// What `components/profile/api_keys.html` shows.
#[derive(Serialize)]
pub struct ApiKeys {
    rows: Vec<Row>,
    /// The one just made, whole: only the answer that made it has it.
    fresh: Option<String>,
    /// The one holding the staff: the main one of a network.
    server: String,
    /// The right the form proposes.
    right: &'static str,
}

#[derive(Serialize)]
struct Row {
    id: String,
    name: String,
    rights: Vec<String>,
    /// Its first characters: the whole key is shown once, when it is made.
    shown: String,
    used: String,
}

impl ApiKeys {
    /// `guild_id`: the server holding the staff; `fresh`: the key just made.
    pub fn of(keys: &[ApiKey], guild_id: &str, fresh: Option<&str>, zone: &Tz) -> Self {
        Self {
            rows: keys
                .iter()
                .map(|key| Row {
                    id: key.id.clone(),
                    name: key.name.clone(),
                    rights: key
                        .permissions
                        .iter()
                        .map(|right| {
                            if right == RECRUITMENT {
                                text("nav_recruitment")
                            } else {
                                right.clone()
                            }
                        })
                        .collect(),
                    shown: key.display_key.clone(),
                    used: text_with(
                        "pf_used_on",
                        &[("date", &day_or_dash(key.last_used_at.as_ref(), zone))],
                    ),
                })
                .collect(),
            fresh: fresh.map(str::to_string),
            server: guild_id.to_string(),
            right: RECRUITMENT,
        }
    }
}
