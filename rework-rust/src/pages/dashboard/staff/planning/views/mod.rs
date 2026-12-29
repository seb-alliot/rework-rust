//! The planning drawn: the week and its hours, the team over a day, the list,
//! the month.
mod blocks;
mod list;
mod month;
mod team;
mod week;

use runique::chrono::{Datelike, NaiveDate, TimeDelta};

use super::{
    Rights,
    address::{Address, View},
    answer::Person,
    clock::{Clock, monday_of, short_day},
    items::{DayBounds, Item, Layer},
};

pub use list::{Answer, Face, List, Request};
pub use month::Month;
pub use team::Team;
pub use week::{StripDay, Week};

const DAYS_PER_WEEK: i64 = 7;

const MINUTES_PER_HOUR: i64 = 60;

/// The colors of `planning.css` for the staff.
const PERSON_COLORS: usize = 8;

/// What the views draw.
pub struct Scene<'a> {
    pub clock: Clock,
    pub address: &'a Address<'a>,
    /// Without the absences left to decide.
    pub items: Vec<Item<'a>>,
    /// The absences the member may decide.
    pub requests: Vec<Item<'a>>,
    pub shows_requests: bool,
    pub staff: &'a [&'a Person],
    pub chosen: &'a [&'a str],
    /// The member's own record.
    pub me: Option<&'a str>,
    pub rights: &'a Rights<'a>,
    pub by_person: bool,
    pub keeps_weekend: bool,
    pub only: Option<Layer>,
}

/// The days `view` shows, and what the bot is asked for.
pub fn days_shown(view: View, day: NaiveDate) -> Vec<NaiveDate> {
    let (first, count) = match view {
        View::Week | View::Day | View::Team | View::List => (monday_of(day), DAYS_PER_WEEK),
        View::Month => {
            let start = day.with_day(1).unwrap_or(day);
            let first = monday_of(start);
            let after = start
                .checked_add_months(runique::chrono::Months::new(1))
                .unwrap_or(start);
            let weeks = ((after - first).num_days() + DAYS_PER_WEEK - 1) / DAYS_PER_WEEK;
            (first, weeks * DAYS_PER_WEEK)
        }
    };
    (0..count)
        .map(|index| first + TimeDelta::days(index))
        .collect()
}

/// `21 déc.`, or `21 déc. – 23 déc.`
pub fn period(first: NaiveDate, last: Option<NaiveDate>) -> String {
    match last {
        Some(last) if last == first => short_day(first),
        Some(last) => format!("{} – {}", short_day(first), short_day(last)),
        None => format!("{} →", short_day(first)),
    }
}

fn percent(part: i64, whole: i64) -> f64 {
    part as f64 * 100.0 / whole as f64
}

impl<'a> Scene<'a> {
    /// All that is shown, and whether it is left to decide.
    fn drawn(&self) -> impl Iterator<Item = (&Item<'a>, bool)> {
        let items = self.items.iter().map(|item| (item, false));
        items.chain(self.requests_shown().map(|item| (item, true)))
    }

    fn is_free(&self, day: NaiveDate) -> bool {
        let whole = DayBounds::of(day, &self.clock);
        !self.drawn().any(|(item, _)| item.covers(&whole))
    }

    /// What is on `day`, then what is left to decide on it, by start.
    fn on(&self, day: NaiveDate) -> Vec<(&Item<'a>, bool)> {
        let whole = DayBounds::of(day, &self.clock);
        let mut found: Vec<_> = self
            .drawn()
            .filter(|(item, _)| item.covers(&whole))
            .collect();
        found.sort_by_key(|(item, _)| (item.start, item.end));
        found
    }

    fn color(&self, item: &Item) -> String {
        let index = item
            .owner()
            .filter(|_| self.by_person)
            .and_then(|owner| self.staff.iter().position(|person| person.id == owner));
        match index {
            Some(index) => person_color(index),
            None => format!("layer--{}", item.layer.about().key),
        }
    }

    /// The people picked, or the whole staff when it is only one.
    fn people_shown(&self) -> impl Iterator<Item = &'a Person> {
        let picks = self.chosen.len() > 1;
        self.staff
            .iter()
            .copied()
            .filter(move |person| !picks || self.chosen.contains(&person.id.as_str()))
    }
}

/// The class of the color of the staff's `index`th member.
pub fn person_color(index: usize) -> String {
    format!("person--{}", index % PERSON_COLORS + 1)
}
