//! Whether the bot's timers read an expression: `cron.validate` of `node-cron` 3, which
//! takes the names of the months and days, and an optional field for the seconds. Its
//! steps only keep the multiples of the step: `5/2` is refused.
use base_writing::sent_values::leading_number;

/// Every value a field may name, and what `*` stands for.
const FIELDS: [((i64, i64), &str); 6] = [
    ((0, 59), "0-59"),
    ((0, 59), "0-59"),
    ((0, 23), "0-23"),
    ((1, 31), "1-31"),
    ((1, 12), "1-12"),
    ((0, 7), "0-6"),
];

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
const WEEKDAYS: [&str; 7] = [
    "sunday",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
];

/// The fields of the months and of the days of the week.
const MONTH: usize = 4;
const WEEKDAY: usize = 5;

/// No field goes near it: a range past it is refused without being counted.
const FAR: i64 = 1000;

pub fn is_valid(expression: &str) -> bool {
    let mut fields: Vec<&str> = expression.split_whitespace().collect();
    if fields.len() == FIELDS.len() - 1 {
        fields.insert(0, "0");
    }
    fields.len() == FIELDS.len()
        && fields
            .into_iter()
            .enumerate()
            .all(|(at, field)| is_field_valid(at, field))
}

fn is_field_valid(at: usize, field: &str) -> bool {
    let ((least, most), whole) = FIELDS[at];
    let mut field = field.to_ascii_lowercase();
    match at {
        MONTH => field = numbered(field, &MONTHS, 1),
        WEEKDAY => field = numbered(field.replacen('7', "0", 1), &WEEKDAYS, 0),
        _ => {}
    }
    let field = field.replacen('*', whole, 1);
    let Some(field) = spread(&field) else {
        return false;
    };
    let values: Vec<Option<i64>> = match field.rsplit_once('/') {
        Some((values, step)) if !step.is_empty() && !step.contains(',') => {
            let Some(step) = step.parse::<i64>().ok().filter(|step| *step > 0) else {
                return false;
            };
            let values = values.split(',').filter_map(leading_number);
            values.filter(|value| value % step == 0).map(Some).collect()
        }
        _ => field.split(',').map(leading_number).collect(),
    };
    let is_within =
        |value: &Option<i64>| value.is_some_and(|value| (least..=most).contains(&value));
    !values.is_empty() && values.iter().all(is_within)
}

/// The field with the numbers of the months or days it names, in full or by their
/// first three letters.
fn numbered(mut field: String, names: &[&str], first: usize) -> String {
    let full = names.iter().copied();
    let short = names.iter().map(|name| &name[..3]);
    for (at, name) in full.enumerate().chain(short.enumerate()) {
        if field.contains(name) {
            field = field.replace(name, &(first + at).to_string());
        }
    }
    field
}

/// The field with each value of its ranges, written in either order; `None` for one that
/// goes too far.
fn spread(field: &str) -> Option<String> {
    let mut spread: Vec<String> = Vec::new();
    for part in field.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((range, step)) => (range, format!("/{step}")),
            None => (part, String::new()),
        };
        let bounds = range
            .split_once('-')
            .and_then(|(from, to)| Some((from.parse::<i64>().ok()?, to.parse::<i64>().ok()?)));
        let Some((from, to)) = bounds else {
            spread.push(part.to_string());
            continue;
        };
        if from.max(to) > FAR {
            return None;
        }
        let values = from.min(to)..=from.max(to);
        let values: Vec<String> = values.map(|value| value.to_string()).collect();
        spread.push(format!("{}{step}", values.join(",")));
    }
    Some(spread.join(","))
}
