//! The hours of the week the staff is free, as `components/planning/availability.html`
//! shows them: on the server's clock, where they are kept in UTC.
use std::collections::{HashMap, HashSet};

use runique::{
    chrono::{Datelike, NaiveTime, TimeDelta, Timelike},
    prelude::*,
};

use super::picks;
use crate::{
    address::Address,
    answer::{Named, Staff},
    clock::{Clock, monday_of, short_weekday},
};
use dashboard_frame::visit::member_visit::Visit;
use guild_staff::agenda::availability;
use tools::answers::route_answers::read_answer;

pub const PATH: &str = "/availability";
pub const TEAM_PATH: &str = "/availability/team";
const DAYS: i64 = 7;
const HOURS: i64 = 24;

/// `/staff-availability`
#[derive(Default, Deserialize)]
struct Availabilities {
    availabilities: Vec<FreeHours>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FreeHours {
    user_id: String,
    cells: HashSet<i64>,
}

/// What the component calls `availability`.
#[derive(Serialize)]
pub struct ShownAvailability<'a> {
    address: String,
    team_address: String,
    days: Vec<String>,
    hours: Vec<ShownHour>,
    people: Vec<Named<'a>>,
}

#[derive(Serialize)]
struct ShownHour {
    name: String,
    cells: Vec<Cell>,
}

#[derive(Serialize)]
struct Cell {
    /// Its hour of the week in UTC, from Monday.
    value: i64,
    label: String,
    is_free: bool,
}

#[derive(Serialize)]
pub struct CommonHours {
    is_asked: bool,
    slots: Vec<String>,
}

/// The week on the server's clock. The one shown sets the summer time.
struct Week<'a> {
    clock: &'a Clock,
}

impl Week<'_> {
    /// `Lun.`
    fn day_name(&self, day: i64) -> String {
        short_weekday(monday_of(self.clock.today()) + TimeDelta::days(day))
    }

    /// The hour in UTC of an hour written on the clock.
    fn in_utc(&self, day: i64, hour: i64) -> i64 {
        let day = monday_of(self.clock.today()) + TimeDelta::days(day);
        let written = day.and_time(NaiveTime::MIN) + TimeDelta::hours(hour);
        let at = self.clock.instant(written);
        i64::from(at.weekday().num_days_from_monday()) * HOURS + i64::from(at.hour())
    }
}

/// `18:00`
fn hour_name(hour: i64) -> String {
    format!("{hour:02}:00")
}

async fn free_hours(visit: &Visit) -> HashMap<String, HashSet<i64>> {
    let read = availability::read(visit.engine(), visit.member.clone());
    let read: Availabilities = read_answer(read).await.unwrap_or_default();
    let by_member = read.availabilities.into_iter();
    by_member.map(|own| (own.user_id, own.cells)).collect()
}

pub async fn shown<'a>(
    visit: &Visit,
    address: &Address<'_>,
    clock: &Clock,
    staff: &'a Staff,
) -> ShownAvailability<'a> {
    let week = Week { clock };
    let free = free_hours(visit).await;
    let mine = free.get(visit.member.session.user_id.as_str());
    let days: Vec<String> = (0..DAYS).map(|day| week.day_name(day)).collect();
    let hours = (0..HOURS).map(|hour| {
        let name = hour_name(hour);
        let cells = (0..DAYS).zip(&days).map(|(day, day_name)| {
            let value = week.in_utc(day, hour);
            Cell {
                value,
                label: format!("{day_name} {name}"),
                is_free: mine.is_some_and(|mine| mine.contains(&value)),
            }
        });
        ShownHour {
            cells: cells.collect(),
            name,
        }
    });
    ShownAvailability {
        address: address.to(PATH),
        team_address: address.to(TEAM_PATH),
        hours: hours.collect(),
        people: picks(staff).collect(),
        days,
    }
}

/// When all of `people` are free, the hours that follow being joined. `painted`: what
/// the member shows of their own, saved or not.
pub async fn common(
    visit: &Visit,
    clock: &Clock,
    people: &[String],
    painted: HashSet<i64>,
) -> CommonHours {
    let is_asked = !people.is_empty();
    if !is_asked {
        return CommonHours {
            is_asked,
            slots: Vec::new(),
        };
    }
    let mut free = free_hours(visit).await;
    free.insert(visit.member.session.user_id.clone(), painted);
    let all_free = |cell: i64| {
        people
            .iter()
            .all(|id| free.get(id).is_some_and(|hours| hours.contains(&cell)))
    };
    let week = Week { clock };
    let mut slots = Vec::new();
    for day in 0..DAYS {
        let mut since = None;
        // The hour after the last one closes what is still open.
        for hour in 0..=HOURS {
            if hour < HOURS && all_free(week.in_utc(day, hour)) {
                since.get_or_insert(hour);
            } else if let Some(from) = since.take() {
                let name = week.day_name(day);
                slots.push(format!("{name} {}–{}", hour_name(from), hour_name(hour)));
            }
        }
    }
    CommonHours { is_asked, slots }
}
