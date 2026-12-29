//! A calendar file as calendars read it (iCalendar, RFC 5545).
use runique::chrono::TimeDelta;
use runique::prelude::*;

/// The longest line, in bytes.
const LONGEST_LINE: usize = 75;
/// What an event without an end lasts.
const USUAL_LENGTH: TimeDelta = TimeDelta::minutes(30);

pub struct CalendarEvent {
    /// Tells it from the others, and stays the same at each reading.
    pub id: String,
    pub start: NaiveDateTime,
    pub end: Option<NaiveDateTime>,
    pub is_all_day: bool,
    pub title: String,
    pub description: Option<String>,
}

/// The calendar `name` with its `events`.
pub fn written(name: &str, events: &[CalendarEvent], now: NaiveDateTime) -> String {
    let mut file = String::new();
    let mut write = |line: &str| {
        write_folded(&mut file, line);
    };
    write("BEGIN:VCALENDAR");
    write("VERSION:2.0");
    write("PRODID:-//Kotbo//Planning//FR");
    write("CALSCALE:GREGORIAN");
    write(&format!("X-WR-CALNAME:{}", escaped(name)));
    for event in events {
        write("BEGIN:VEVENT");
        write(&format!("UID:{}@kotbo", event.id));
        write(&format!("DTSTAMP:{}", moment(now)));
        if event.is_all_day {
            let end = event.end.unwrap_or(event.start + TimeDelta::days(1));
            write(&format!("DTSTART;VALUE=DATE:{}", day(event.start)));
            write(&format!("DTEND;VALUE=DATE:{}", day(end)));
        } else {
            let end = event.end.unwrap_or(event.start + USUAL_LENGTH);
            write(&format!("DTSTART:{}", moment(event.start)));
            write(&format!("DTEND:{}", moment(end)));
        }
        write(&format!("SUMMARY:{}", escaped(&event.title)));
        let description = event.description.as_deref();
        if let Some(description) = description.filter(|text| !text.is_empty()) {
            write(&format!("DESCRIPTION:{}", escaped(description)));
        }
        write("END:VEVENT");
    }
    write("END:VCALENDAR");
    file
}

fn moment(date: NaiveDateTime) -> String {
    date.format("%Y%m%dT%H%M%SZ").to_string()
}

fn day(date: NaiveDateTime) -> String {
    date.format("%Y%m%d").to_string()
}

/// `text` without what would end its line or its value.
fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace('\n', "\\n")
}

/// Adds `line`, in several when it is too long: the next ones start with a space.
fn write_folded(file: &mut String, line: &str) {
    let mut length = 0;
    for letter in line.chars() {
        if length + letter.len_utf8() > LONGEST_LINE {
            file.push_str("\r\n ");
            length = 1;
        }
        file.push(letter);
        length += letter.len_utf8();
    }
    file.push_str("\r\n");
}
