//! The members in jail.
use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::{date_and_time, text, text_with};

/// `/raid-protection/jail/members`.
#[derive(Deserialize)]
pub struct Jails {
    pub jails: Vec<Jail>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Jail {
    pub user_id: String,
    source: String,
    pub(super) reason: Option<String>,
    release_at: Option<DateTime<Utc>>,
}

/// Why a member is in the jail.
const JAIL_SOURCES: &[(&str, &str)] = &[
    ("MANUAL", "arx_jail_src_manual"),
    ("SERVER_TAG", "arx_jail_src_server_tag"),
    ("ACCOUNT_AGE", "arx_jail_src_account_age"),
    ("DISCORD_QUARANTINE", "arx_jail_src_discord"),
    ("HONEYPOT", "Honeypot"),
    ("VISION", "sec_tab_antiraid_vision"),
];

#[derive(Serialize)]
pub struct Jailed {
    name: String,
    why: String,
    until: String,
}

impl Jailed {
    /// `name`: the member's, or their id.
    pub fn of(jail: Jail, name: String, zone: &chrono_tz::Tz) -> Self {
        let source = JAIL_SOURCES
            .iter()
            .find(|(source, _)| *source == jail.source)
            .map_or_else(
                || jail.source.clone(),
                |(_, label)| {
                    if label.contains('_') {
                        text(label)
                    } else {
                        sea_orm::Iden::to_string(label)
                    }
                },
            );
        Self {
            name,
            why: match jail.reason {
                Some(reason) if !reason.is_empty() => format!("{source} · {reason}"),
                _ => source,
            },
            until: jail.release_at.map_or_else(
                || text("arx_jail_permanent"),
                |date| text_with("arx_jail_until", &[("date", &date_and_time(&date, zone))]),
            ),
        }
    }
}
