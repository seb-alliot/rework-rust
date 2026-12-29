//! « Dates à retenir » of a member, the closest first.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use page_sanctions::labels::type_label;
use tools::writing::{
    local_dates::{LocalDate, Written},
    translated_texts::{text, text_with},
};

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Event {
    JoinAnniversary {
        years: i64,
    },
    Birthday,
    #[serde(rename_all = "camelCase")]
    SanctionEnd {
        sanction_type: String,
        at: DateTime<Utc>,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyDate {
    #[serde(flatten)]
    event: Event,
    /// `2026-12-25`
    on: String,
    in_days: i64,
}

#[derive(Serialize)]
pub struct ShownDate {
    icon: &'static str,
    label: String,
    date: LocalDate,
    /// « Demain ».
    when: String,
}

impl KeyDate {
    pub fn shown(&self, zone: &Tz) -> ShownDate {
        let day = || LocalDate::of_day(&self.on, Written::Day, zone);
        let (icon, label, date) = match &self.event {
            Event::JoinAnniversary { years: 1 } => ("calendar", text("mp_key_join_one"), day()),
            Event::JoinAnniversary { years } => {
                let label = text_with("mp_key_join", &[("count", &years.to_string())]);
                ("calendar", label, day())
            }
            Event::Birthday => ("gift", text("mp_key_birthday"), day()),
            Event::SanctionEnd { sanction_type, at } => (
                "shield",
                text_with(
                    "mp_key_sanction_end",
                    &[("type", &type_label(sanction_type, None))],
                ),
                LocalDate::of(at, Written::Moment, zone),
            ),
        };
        ShownDate {
            icon,
            label,
            date,
            when: match self.in_days {
                0 => text("mp_today"),
                1 => text("mp_key_tomorrow"),
                days => text_with("mp_key_in_days", &[("count", &days.to_string())]),
            },
        }
    }
}
