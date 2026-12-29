//! When the support answers: a slot by day of the week at most, in the timezone of the
//! server. One that ends before it starts ends on the next day.
use runique::chrono::NaiveTime;
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

/// What the names of the fields of a day start with: `ticketSupportHours_{day}_…`.
pub const HOURS: &str = "ticketSupportHours";

/// `HH:MM`, on 24 hours.
fn is_time(text: &str) -> bool {
    let mut letters = text.bytes().enumerate();
    let is_written_so = text.len() == 5
        && letters.all(|(at, letter)| match at {
            2 => letter == b':',
            _ => letter.is_ascii_digit(),
        });
    is_written_so && NaiveTime::parse_from_str(text, "%H:%M").is_ok()
}

/// The slots among what is `sent`, from Sunday, which is 0; `None` without any.
pub fn support_hours(sent: &Value) -> Option<Value> {
    let mut slots: [Option<Value>; 7] = Default::default();
    for item in sent.as_array()? {
        let day = item.get("day").and_then(Value::as_f64);
        let day = day.filter(|day| day.fract() == 0.0 && (0.0..7.0).contains(day));
        let time = |name: &str| {
            let time = item.get(name).and_then(Value::as_str);
            time.filter(|time| is_time(time))
        };
        if let (Some(day), Some(from), Some(to)) = (day, time("from"), time("to")) {
            let day = day as usize;
            slots[day] = Some(json!({ "day": day, "from": from, "to": to }));
        }
    }
    let slots: Vec<Value> = slots.into_iter().flatten().collect();
    (!slots.is_empty()).then(|| Value::from(slots))
}

/// The slots of the days ticked in the form of the page.
pub fn hours_sent(sent: &StrMap) -> Option<Value> {
    let slots: Vec<Value> = (0..7)
        .filter(|day| sent.contains_key(&format!("{HOURS}_{day}_open")))
        .map(|day| {
            let mut slot = Map::new();
            slot.insert("day".into(), json!(day));
            for name in ["from", "to"] {
                let time = sent.get(&format!("{HOURS}_{day}_{name}"));
                slot.insert(name.into(), json!(time));
            }
            Value::Object(slot)
        })
        .collect();
    support_hours(&Value::from(slots))
}
