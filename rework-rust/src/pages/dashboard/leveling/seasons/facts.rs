//! The panel on the side: the season played, the next one and the last.
use runique::prelude::*;

use super::Reader;
use tools::{
    forms::form_choices::channel_name,
    writing::translated_texts::{day, text, text_with},
};

/// A line of the panel on the side.
#[derive(Serialize)]
pub(super) struct Fact {
    label: String,
    value: String,
}

impl Reader<'_> {
    pub(super) fn facts(&self) -> Vec<Fact> {
        let fact = |label: &str, value: String| Fact {
            label: text(label),
            value,
        };
        let none = || text("sea_status_none");
        let active = self.answer.active_season.as_ref();
        let mut facts = vec![fact(
            "sea_status_current",
            active.map_or_else(none, |season| season.name.clone()),
        )];
        if let Some(season) = active {
            let channel = season.announce_channel_id.as_deref();
            facts.extend([
                fact(
                    "sea_stat_days_left",
                    season.days_left(Utc::now()).to_string(),
                ),
                fact("sea_status_rewards", season.count_rewards().to_string()),
                fact(
                    "sea_announce_channel_label",
                    channel.map_or_else(none, |id| channel_name(id, &self.channels)),
                ),
                fact(
                    "sea_status_auto_renew",
                    text(if season.auto_renew {
                        "sea_status_on"
                    } else {
                        "sea_status_off"
                    }),
                ),
            ]);
        }
        let next = self.answer.next().map(|season| {
            let date = day(&season.start_date, &self.zone);
            text_with(
                "sea_status_next_value",
                &[("name", &season.name), ("date", &date)],
            )
        });
        let last = self.answer.last_ended();
        facts.extend([
            fact("sea_status_next", next.unwrap_or_else(none)),
            fact(
                "sea_status_last_ended",
                last.map_or_else(
                    || text("sea_status_never"),
                    |season| day(&season.end_date, &self.zone),
                ),
            ),
        ]);
        facts
    }
}
