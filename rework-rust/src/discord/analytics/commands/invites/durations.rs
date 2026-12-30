//! How long an invitation serves, as somebody writes it: `30m`, `1h 30min`, `7j`,
//! `jamais` (`apps/bot/src/utils/sanctionDuration.ts`).
const SECOND: f64 = 1000.0;
const MINUTE: f64 = 60.0 * SECOND;
const HOUR: f64 = 60.0 * MINUTE;
const DAY: f64 = 24.0 * HOUR;

/// As Discord does when nothing is chosen.
const USUAL_SEC: f64 = 24.0 * 3600.0;

/// In seconds, 0 for ever; `None` when it can't be read.
pub fn seconds_in(typed: Option<&str>) -> Option<f64> {
    let typed = typed.unwrap_or_default().trim().to_lowercase();
    match typed.as_str() {
        "" => Some(USUAL_SEC),
        "0" | "never" | "jamais" => Some(0.0),
        typed => milliseconds_in(typed).map(|total| (total / SECOND).round()),
    }
}

/// The sum of the amounts written in `text`, whatever is around them.
fn milliseconds_in(text: &str) -> Option<f64> {
    let text = text.replace(',', ".");
    let mut rest = text.as_str();
    let mut total = 0.0;
    while let Some(start) = rest.find(|letter: char| letter.is_ascii_digit()) {
        rest = &rest[start..];
        let Some((number, unit, after)) = amount(rest) else {
            rest = &rest[digits(rest)..];
            continue;
        };
        let value: f64 = number.parse().ok()?;
        if !value.is_finite() || value <= 0.0 {
            return None;
        }
        total += (value * length_of(unit)?).round();
        rest = after;
    }
    (total >= SECOND).then_some(total)
}

/// The number `text` starts with, the unit after it, and what follows.
fn amount(text: &str) -> Option<(&str, &str, &str)> {
    let whole = digits(text);
    let decimals = text[whole..].strip_prefix('.').map_or(0, digits);
    let end = if decimals > 0 {
        whole + 1 + decimals
    } else {
        whole
    };
    let (number, after) = text.split_at(end);
    let after = after.trim_start();
    let letters = after.bytes().take_while(u8::is_ascii_alphabetic).count();
    let (unit, after) = after.split_at(letters);
    (letters > 0).then_some((number, unit, after))
}

fn digits(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

/// In milliseconds. A month has thirty days here, a year 365.
fn length_of(unit: &str) -> Option<f64> {
    Some(match unit {
        "s" | "sec" | "secs" | "seconde" | "secondes" => SECOND,
        "m" | "min" | "mins" | "minute" | "minutes" => MINUTE,
        "h" | "heure" | "heures" => HOUR,
        "d" | "j" | "jour" | "jours" => DAY,
        "w" | "semaine" | "semaines" => 7.0 * DAY,
        "mo" | "mois" | "month" | "months" => 30.0 * DAY,
        "y" | "an" | "ans" | "year" | "years" => 365.0 * DAY,
        _ => return None,
    })
}
