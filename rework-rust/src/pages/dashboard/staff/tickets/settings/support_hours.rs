//! When the support answers, a line by day of the week, with its slots.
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
    /// From Sunday, which is 0, as the settings count.
    number: u64,
    name: &'static str,
    is_open: bool,
    /// Never empty: a day still closed has the slot it opens with.
    slots: Vec<Slot<'a>>,
    opens: String,
    closes: String,
    switch: String,
    adds: String,
    removes: String,
}

#[derive(Serialize)]
struct Slot<'a> {
    from: &'a str,
    to: &'a str,
}

/// From Monday, where the settings count from Sunday.
pub(super) fn days_of(config: &Map<String, Value>) -> Vec<Day<'_>> {
    (0..7)
        .map(|from_monday| {
            let day = (from_monday + 1) % 7;
            let mut slots: Vec<Slot> = objects(config, "ticketSupportHours")
                .filter(|slot| slot.get("day").and_then(Value::as_u64) == Some(day))
                .map(|slot| Slot {
                    from: string(slot, "from"),
                    to: string(slot, "to"),
                })
                .collect();
            let is_open = !slots.is_empty();
            if !is_open {
                slots.push(Slot {
                    from: "09:00",
                    to: "18:00",
                });
            }
            let name = weekday_name(from_monday as usize);
            let of_day = |key: &str| text_with(key, &[("day", name)]);
            Day {
                field: format!("{HOURS}_{day}"),
                number: day,
                name,
                is_open,
                slots,
                opens: of_day("tkh_from"),
                closes: of_day("tkh_to"),
                switch: of_day("tkh_open_day"),
                adds: of_day("tkh_add_slot_day"),
                removes: of_day("tkh_remove_slot"),
            }
        })
        .collect()
}
