//! When the support of a server answers, as its members read it: Discord shows each
//! hour in the timezone of who reads.
// Bot: ticketSupportHours.ts.
use runique::chrono::{Datelike, NaiveTime, TimeDelta, TimeZone};
use runique::{prelude::*, translation::Lang};

use super::{replaced, said, said_with};
use crate::{formulaires::slots_in, setup::settings::TicketSettings};
use base_database::db::now;
use base_scheduling::{calendar::instant_at, time_zones::zone_of};

/// The days of a week, from Monday; 0 is Sunday.
const WEEK: [u8; 7] = [1, 2, 3, 4, 5, 6, 0];

/// The support answers from `start` to `end`.
struct Window {
    day: u8,
    start: NaiveDateTime,
    end: NaiveDateTime,
}

/// The windows from yesterday, which may still run, to the seven days ahead, the first to
/// open first; `None` for a server without hours.
fn windows(settings: &TicketSettings, now: NaiveDateTime) -> Option<Vec<Window>> {
    let time = |written: &str| NaiveTime::parse_from_str(written, "%H:%M").ok();
    let slots: Vec<(u8, NaiveTime, NaiveTime)> = slots_in(settings.ticket_support_hours.as_ref()?)
        .iter()
        .filter_map(|slot| Some((slot.day, time(&slot.from)?, time(&slot.to)?)))
        .collect();
    if slots.is_empty() {
        return None;
    }
    let zone = zone_of(Some(&settings.timezone));
    let today = zone.from_utc_datetime(&now).date_naive();
    let windows = (-1..=7).flat_map(|ahead| {
        let date = today + TimeDelta::days(ahead);
        let weekday = date.weekday().num_days_from_sunday();
        let of_the_day = slots
            .iter()
            .filter(move |slot| u32::from(slot.0) == weekday);
        of_the_day.map(move |(day, from, to)| {
            // One that ends before it starts ends on the next day.
            let last = date + TimeDelta::days(i64::from(to <= from));
            Window {
                day: *day,
                start: instant_at(zone, date.and_time(*from)),
                end: instant_at(zone, last.and_time(*to)),
            }
        })
    });
    let mut windows: Vec<Window> = windows.collect();
    windows.sort_by_key(|open| open.start);
    Some(windows)
}

/// When the support opens next; `None` while it answers, and without hours.
fn closed_until(settings: &TicketSettings) -> Option<NaiveDateTime> {
    let now = now();
    let windows = windows(settings, now)?;
    if windows
        .iter()
        .any(|open| open.start <= now && now < open.end)
    {
        return None;
    }
    let mut starts = windows.iter().map(|open| open.start);
    starts.find(|start| *start > now)
}

fn stamp(at: NaiveDateTime, style: char) -> String {
    format!("<t:{}:{style}>", at.and_utc().timestamp())
}

/// The hours under a panel, `None` for a server without any.
pub(crate) fn shown(settings: &TicketSettings, lang: &Lang) -> Option<String> {
    let now = now();
    let mut ahead = windows(settings, now)?;
    ahead.retain(|open| open.end > now);
    let lines = WEEK.iter().filter_map(|day| {
        let mut of_the_day = ahead.iter().filter(|open| open.day == *day).peekable();
        let first = of_the_day.peek()?.start;
        // The same day of the next week isn't told again.
        let hours: Vec<String> = of_the_day
            .filter(|open| open.start - first < TimeDelta::days(1))
            .map(|open| format!("{} – {}", stamp(open.start, 't'), stamp(open.end, 't')))
            .collect();
        let name = lang.get(&format!("dashboard.pulse_day_{day}")).into_owned();
        Some(format!("**{name}** : {}", hours.join(" · ")))
    });
    let lines: Vec<String> = lines.collect();
    let heading = said(lang, "tkh_heading");
    Some(format!("**{heading}**\n{}", lines.join("\n")))
}

/// The text of the server for who writes while the support is closed, `usual` when it
/// wrote none.
fn closed(settings: &TicketSettings, lang: &Lang, usual: &str) -> Option<String> {
    let next = closed_until(settings)?;
    let (next, relative) = (stamp(next, 'F'), stamp(next, 'R'));
    let values = [("next", next.as_str()), ("relative", relative.as_str())];
    let written = settings.ticket_out_of_hours_message.trim();
    Some(if written.is_empty() {
        said_with(lang, usual, &values)
    } else {
        replaced(written, &values)
    })
}

/// What a member who opens a ticket out of hours is told.
pub(crate) fn notice(settings: &TicketSettings, lang: &Lang) -> Option<String> {
    closed(settings, lang, "tkh_closed_notice")
}

/// Why no ticket opens now, when the server refuses them out of hours.
pub(crate) fn refusal(settings: &TicketSettings, lang: &Lang) -> Option<String> {
    let is_blocked = settings.ticket_out_of_hours_mode == "BLOCK";
    is_blocked.then(|| closed(settings, lang, "tkh_closed_refusal"))?
}
