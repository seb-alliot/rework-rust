//! The settings of the advent calendar and of the egg hunt, kept in the
//! `config` of the event (`packages/shared/src/seasonalEvents/policy.ts`): any
//! value missing or wrong becomes the usual one, a number too large or too
//! small is brought back within its limits.
use std::ops::RangeInclusive;

use runique::{
    chrono::{Datelike, NaiveTime, TimeDelta},
    prelude::{
        NaiveDate, NaiveDateTime,
        serde_json::{Value, json},
    },
};

use base_database::db::now;
use base_writing::{
    format::{is_discord_id, iso_date},
    sent_values::{cut_text, date_in, number, text},
};

const AMOUNTS: RangeInclusive<i32> = 0..=100_000;
const DAYS: RangeInclusive<i32> = 1..=31;
const USUAL_DAYS: i32 = 24;
const LONGEST_MESSAGE: usize = 500;
const MOST_CHANNELS: usize = 10;
const LONGEST_HUNT: TimeDelta = TimeDelta::days(31);
/// From Good Friday to the end of Easter Monday, but for its last minute.
const USUAL_HUNT: TimeDelta = TimeDelta::minutes(4 * 24 * 60 - 1);

/// Only a number, or one written in a text: `null` isn't 0 here.
fn whole_number_within(sent: Option<&Value>, limits: RangeInclusive<i32>, usual: i32) -> i32 {
    let sent = sent.filter(|sent| matches!(sent, Value::Number(_) | Value::String(_)));
    number(sent).map_or(usual, |number| {
        let (least, most) = (f64::from(*limits.start()), f64::from(*limits.end()));
        number.round().clamp(least, most) as i32
    })
}

fn discord_id(sent: Option<&Value>) -> Option<&str> {
    sent.and_then(Value::as_str).filter(|id| is_discord_id(id))
}

/// The coins of the adventure, or the experience of the levels.
fn reward(sent: Option<&Value>) -> &'static str {
    match sent.and_then(Value::as_str) {
        Some("XP") => "XP",
        _ => "COINS",
    }
}

/// A day that exists, written `2026-12-01`.
fn day(sent: Option<&Value>) -> Option<&str> {
    let day = sent.and_then(Value::as_str)?;
    let read = NaiveDate::parse_from_str(day, "%Y-%m-%d").ok()?;
    (read.format("%Y-%m-%d").to_string() == day).then_some(day)
}

fn instant(sent: Option<&Value>) -> Option<NaiveDateTime> {
    let date = date_in(sent.and_then(Value::as_str)?)?;
    // Beyond, adding days to it may leave the dates that can be written.
    (0..=9999).contains(&date.year()).then_some(date)
}

/// The settings of an advent calendar: 24 days from the 1st of the next
/// December that isn't over, Christmas included.
pub fn advent(sent: Option<&Value>) -> Value {
    let field = |name: &str| sent.and_then(|sent| sent.get(name));
    let days = whole_number_within(field("days"), DAYS, USUAL_DAYS);
    let messages: Vec<&str> = field("messages")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(days as usize)
        .map(|message| cut_text(text(Some(message)), LONGEST_MESSAGE))
        .collect();
    let today = now();
    let is_over = today.month() == 12 && today.day() > 25;
    let usual_start = format!("{}-12-01", today.year() + i32::from(is_over));
    json!({
        "startDate": day(field("startDate")).unwrap_or(&usual_start),
        "days": days,
        "rewardType": reward(field("rewardType")),
        "dailyAmount": whole_number_within(field("dailyAmount"), AMOUNTS, 50),
        "finalAmount": whole_number_within(field("finalAmount"), AMOUNTS, 500),
        "completionRoleId": discord_id(field("completionRoleId")),
        "messages": messages,
    })
}

/// The settings of an egg hunt: over the Easter weekend, unless it is said
/// otherwise.
pub fn egg_hunt(sent: Option<&Value>) -> Value {
    let field = |name: &str| sent.and_then(|sent| sent.get(name));
    let start = instant(field("startAt")).unwrap_or_else(|| usual_hunt_start(now()));
    let mut end = instant(field("endAt")).unwrap_or(start + USUAL_HUNT);
    if end <= start {
        end = start + TimeDelta::days(1);
    }
    if end - start > LONGEST_HUNT {
        end = start + LONGEST_HUNT;
    }
    let mut channel_ids: Vec<&str> = Vec::new();
    let sent_channels = field("channelIds").and_then(Value::as_array);
    for id in sent_channels.into_iter().flatten() {
        if let Some(id) = discord_id(Some(id))
            && channel_ids.iter().all(|kept| *kept != id)
        {
            channel_ids.push(id);
        }
    }
    channel_ids.truncate(MOST_CHANNELS);
    json!({
        "startAt": iso_date(&start),
        "endAt": iso_date(&end),
        "channelIds": channel_ids,
        "eggsPerDay": whole_number_within(field("eggsPerDay"), 1..=96, 12),
        "eggLifetimeMinutes": whole_number_within(field("eggLifetimeMinutes"), 5..=1440, 30),
        "rewardType": reward(field("rewardType")),
        "amount": whole_number_within(field("amount"), AMOUNTS, 25),
        "goldenChance": whole_number_within(field("goldenChance"), 0..=50, 5),
        "goldenMultiplier": whole_number_within(field("goldenMultiplier"), 2..=20, 5),
        "goalEggs": whole_number_within(field("goalEggs"), 0..=10_000, 0),
        "goalRoleId": discord_id(field("goalRoleId")),
    })
}

/// Good Friday, this year's until Easter Monday is over.
fn usual_hunt_start(now: NaiveDateTime) -> NaiveDateTime {
    let two_days = TimeDelta::days(2);
    let easter = easter_sunday(now.year());
    if easter + two_days <= now {
        easter_sunday(now.year() + 1) - two_days
    } else {
        easter - two_days
    }
}

/// Easter in the Gregorian calendar, by the Meeus/Jones/Butcher algorithm.
fn easter_sunday(year: i32) -> NaiveDateTime {
    let a = year % 19;
    let (b, c) = (year / 100, year % 100);
    let (d, e) = (b / 4, b % 4);
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let (i, k) = (c / 4, c % 4);
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let place = h + l - 7 * m + 114;
    // Always a day of March or April.
    NaiveDate::from_ymd_opt(year, (place / 31) as u32, (place % 31 + 1) as u32)
        .unwrap_or_default()
        .and_time(NaiveTime::MIN)
}
