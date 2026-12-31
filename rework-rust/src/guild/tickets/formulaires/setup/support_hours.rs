//! When the support answers: some slots by day of the week, in the timezone of the
//! server. One that ends before it starts ends on the next day.
use runique::{
    chrono::NaiveTime,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

/// What the names of the fields of a day start with: `ticketSupportHours_{day}_…`.
pub const HOURS: &str = "ticketSupportHours";

/// Enough for a day cut hour by hour: with more, the panel gets too long for Discord.
pub const MOST_SLOTS_A_DAY: usize = 12;

/// The support answers on `day`, 0 being Sunday, between two times written `HH:MM`.
#[derive(PartialEq, Serialize)]
pub struct Slot {
    pub day: u8,
    pub from: String,
    pub to: String,
}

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

/// The slots among what is `sent`, from Sunday, each day in the order of its hours.
pub fn slots_in(sent: &Value) -> Vec<Slot> {
    let mut slots: Vec<Slot> = Vec::new();
    for item in sent.as_array().into_iter().flatten() {
        let day = item.get("day").and_then(Value::as_f64);
        let day = day.filter(|day| day.fract() == 0.0 && (0.0..7.0).contains(day));
        let time = |name: &str| {
            let time = item.get(name).and_then(Value::as_str);
            time.filter(|time| is_time(time))
        };
        let (Some(day), Some(from), Some(to)) = (day, time("from"), time("to")) else {
            continue;
        };
        let slot = Slot {
            day: day as u8,
            from: from.to_string(),
            to: to.to_string(),
        };
        let on_the_day = slots.iter().filter(|kept| kept.day == slot.day).count();
        if on_the_day < MOST_SLOTS_A_DAY && !slots.contains(&slot) {
            slots.push(slot);
        }
    }
    slots.sort_by(|one, other| (one.day, &one.from).cmp(&(other.day, &other.from)));
    slots
}

/// The same as they are kept; `None` without any.
pub fn support_hours(sent: &Value) -> Option<Value> {
    let slots = slots_in(sent);
    (!slots.is_empty()).then(|| json!(slots))
}

/// The slots of the days ticked in the form of the page: `…_{day}_{slot}_from` and `_to`.
pub fn hours_sent(sent: &StrMap) -> Option<Value> {
    let days = (0..7).filter(|day| sent.contains_key(&format!("{HOURS}_{day}_open")));
    let slots = days.flat_map(|day| {
        let start = format!("{HOURS}_{day}_");
        sent.iter().filter_map(move |(name, from)| {
            let slot = name.strip_prefix(&start)?.strip_suffix("_from")?;
            let to = sent.get(&format!("{start}{slot}_to"))?;
            Some(json!({ "day": day, "from": from, "to": to }))
        })
    });
    support_hours(&Value::from(slots.collect::<Vec<_>>()))
}
