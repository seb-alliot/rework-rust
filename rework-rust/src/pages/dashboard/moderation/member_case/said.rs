//! How the file writes what it knows: durations, languages, what each kind of
//! sanction looks like.
use chrono::Datelike;
use chrono_tz::Tz;
use runique::prelude::*;

use crate::pages::dashboard::{
    security::sanctions::labels::duration_label,
    shared::{
        local_dates::{LocalDate, Written},
        translated_texts::{text, text_with},
    },
};

/// A line of a list of facts.
#[derive(Serialize)]
pub struct Fact {
    label: String,
    value: LocalDate,
    is_alert: bool,
    /// A language, by its code: the browser knows its name.
    language: Option<String>,
}

impl Fact {
    pub fn new(label: &str, value: String) -> Self {
        Self::dated(label, LocalDate::said(value))
    }

    /// `missing`: the text for who has none.
    pub fn or(label: &str, value: Option<&str>, missing: &str) -> Self {
        Self::new(label, value.map_or_else(|| text(missing), str::to_string))
    }

    pub fn dated(label: &str, value: LocalDate) -> Self {
        Self {
            label: text(label),
            value,
            is_alert: false,
            language: None,
        }
    }

    pub fn moment(label: &str, date: Option<&DateTime<Utc>>, zone: &Tz) -> Self {
        Self::dated(
            label,
            LocalDate::or(date, Written::Precise, zone, "mcm_unknown"),
        )
    }

    pub fn language(label: &str, code: Option<&str>) -> Self {
        Self {
            language: code.map(str::to_string),
            ..Self::or(label, code, "mcm_unknown_f")
        }
    }

    pub fn alert(self) -> Self {
        Self {
            is_alert: true,
            ..self
        }
    }
}

/// `21 déc. 2026`, or `-`.
pub fn day(date: Option<&DateTime<Utc>>, zone: &Tz) -> LocalDate {
    date.map_or_else(
        || LocalDate::said("-".to_string()),
        |date| LocalDate::of(date, Written::Day, zone),
    )
}

/// `1j 2h 3m`, or `0s`.
pub fn lasting(seconds: i64) -> String {
    if seconds > 0 {
        duration_label(Some(seconds))
    } else {
        "0s".to_string()
    }
}

/// `2 ans, 3 mois`; the days under a month.
pub fn time_since(date: Option<&DateTime<Utc>>, zone: &Tz) -> String {
    let Some(date) = date else {
        return text("mcm_unknown");
    };
    let (start, now) = (date.with_timezone(zone), Utc::now().with_timezone(zone));
    let elapsed = (now.year() - start.year()) * 12 + now.month() as i32 - start.month() as i32;
    let (years, months) = (elapsed.div_euclid(12), elapsed.rem_euclid(12));
    let said = |name: &str, count: i64| text_with(name, &[("n", &count.to_string())]);
    let mut parts = Vec::new();
    if years > 0 {
        let name = if years > 1 {
            "mcm_years_other"
        } else {
            "mcm_years_one"
        };
        parts.push(said(name, years.into()));
    }
    if months > 0 {
        parts.push(said("mcm_months", months.into()));
    }
    if !parts.is_empty() {
        return parts.join(", ");
    }
    match (now - start).num_days() {
        ..=0 => text("mcm_today"),
        1 => said("mcm_days_one", 1),
        days => said("mcm_days_other", days),
    }
}

/// The icon of a kind of sanction, and the tone of its color.
pub fn look_of(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "WARN" => ("alert-triangle", "warning"),
        "TIMEOUT" => ("clock", "primary"),
        "KICK" => ("log-out", "warning"),
        "TEMP_BAN" => ("ban", "danger"),
        "BAN" => ("gavel", "danger"),
        "SOFTBAN" => ("eraser", "neutral"),
        "JAIL" => ("lock", "warning"),
        _ => ("shield", "neutral"),
    }
}

/// `one` for one, else `many`, both with their `{count}`.
pub fn counting(count: i64, one: &str, many: &str) -> String {
    let name = if count > 1 { many } else { one };
    text_with(name, &[("count", &count.to_string())])
}

/// How many entries are shown, all of them until they are filtered.
pub fn shown_of(total: usize) -> String {
    text_with("mcm_logs_shown", &[("total", &total.to_string())])
}

pub fn channel(id: &str, names: &HashMap<String, String>) -> String {
    let name = names.get(id).cloned();
    format!(
        "#{}",
        name.unwrap_or_else(|| text("lg_unknown_channel_name"))
    )
}
