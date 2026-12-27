//! When the support answers, a line by day of the week.
use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use super::choices::{objects, string};
use guild_tickets::formulaires::HOURS;
use tools::writing::{clock::weekday_name, translated_texts::text_with};

#[derive(Serialize)]
pub(super) struct Day<'a> {
    /// What the names of its fields start with.
    field: String,
    name: &'static str,
    is_open: bool,
    from: &'a str,
    to: &'a str,
    opens: String,
    closes: String,
    switch: String,
}

/// From Monday, where the settings count from Sunday.
pub(super) fn days_of(config: &Map<String, Value>) -> Vec<Day<'_>> {
    (0..7)
        .map(|from_monday| {
            let day = (from_monday + 1) % 7;
            let slot = objects(config, "ticketSupportHours")
                .find(|slot| slot.get("day").and_then(Value::as_u64) == Some(day));
            let name = weekday_name(from_monday as usize);
            let time = |at: &str, usual| slot.map_or(usual, |slot| string(slot, at));
            Day {
                field: format!("{HOURS}_{day}"),
                name,
                is_open: slot.is_some(),
                from: time("from", "09:00"),
                to: time("to", "18:00"),
                opens: text_with("tkh_from", &[("day", name)]),
                closes: text_with("tkh_to", &[("day", name)]),
                switch: text_with("tkh_open_day", &[("day", name)]),
            }
        })
        .collect()
}
