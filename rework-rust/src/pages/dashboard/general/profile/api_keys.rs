//! The keys the staff member made for their own tools.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{dates::written, saved::ApiKey};
use crate::pages::dashboard::shared::translated_texts::{text, text_with};

/// The only right a key can hold.
const RECRUITMENT: &str = "recruitment:forms";

/// What `components/profile/api_keys.html` shows.
#[derive(Serialize)]
pub struct ApiKeys {
    rows: Vec<Row>,
    creates: String,
    /// The right the form proposes.
    right: &'static str,
}

#[derive(Serialize)]
struct Row {
    name: String,
    rights: Vec<String>,
    /// Its first characters: the whole key is shown once, when it is made.
    shown: String,
    used: String,
    revokes: String,
}

impl ApiKeys {
    /// `guild_id`: the server holding the staff.
    pub fn of(keys: &[ApiKey], guild_id: &str, zone: &Tz) -> Self {
        let api = format!("/api/dashboard/guilds/{guild_id}/api-keys");
        Self {
            rows: keys
                .iter()
                .map(|key| Row {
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
                        &[("date", &written(key.last_used_at.as_ref(), zone))],
                    ),
                    revokes: format!("DELETE {api}/{}", key.id),
                })
                .collect(),
            creates: format!("POST {api}"),
            right: RECRUITMENT,
        }
    }
}
