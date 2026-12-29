//! When the support of a server answers, as its members read it: Discord shows each
//! hour in the timezone of who reads.
// Bot: ticketSupportHours.ts.
use runique::chrono::{Datelike, NaiveTime, TimeDelta, TimeZone};
use runique::{
    prelude::{serde_json::Value, *},
    translation::Lang,
};

use super::{replaced, said, said_with};
use crate::{formulaires::support_hours, setup::settings::TicketSettings};
use base_database::db::now;
use base_scheduling::{calendar::instant_at, time_zones::zone_of};

/// The days of a week, from Monday; 0 is Sunday.
const WEEK: [i64; 7] = [1, 2, 3, 4, 5, 6, 0];

/// The support answers from `start` to `end`.
struct Window {
    day: i64,
    start: NaiveDateTime,
    end: NaiveDateTime,
}

/// The windows from yesterday, which may still run, to the seven days ahead; `None`
/// for a server without hours.
fn windows(settings: &TicketSettings, now: NaiveDateTime) -> Option<Vec<Window>> {
    let slots = support_hours(settings.ticket_support_hours.as_ref()?)?;
    let slots: Vec<(i64, NaiveTime, NaiveTime)> = slots
        .as_array()?
        .iter()
        .filter_map(|slot| {
            let time = |name: &str| {
                let time = slot.get(name).and_then(Value::as_str)?;
                NaiveTime::parse_from_str(time, "%H:%M").ok()
            };
            Some((slot["day"].as_i64()?, time("from")?, time("to")?))
        })
        .collect();
    let zone = zone_of(Some(&settings.timezone));
    let today = zone.from_utc_datetime(&now).date_naive();
    let windows = (-1..=7).filter_map(|ahead| {
        let date = today + TimeDelta::days(ahead);
        let day = i64::from(date.weekday().num_days_from_sunday());
        let (_, from, to) = slots.iter().find(|slot| slot.0 == day)?;
        // One that ends before it starts ends on the next day.
        let last = date + TimeDelta::days(i64::from(to <= from));
        Some(Window {
            day,
            start: instant_at(zone, date.and_time(*from)),
            end: instant_at(zone, last.and_time(*to)),
        })
    });
    Some(windows.collect())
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
        let open = ahead.iter().find(|open| open.day == *day)?;
        let name = lang.get(&format!("dashboard.pulse_day_{day}")).into_owned();
        let (start, end) = (stamp(open.start, 't'), stamp(open.end, 't'));
        Some(format!("**{name}** : {start} – {end}"))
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
