//! The grid of the days of the week and of the hours, as it is sent.
use runique::{
    chrono::{Datelike, NaiveDate},
    prelude::*,
};
use serde::Serializer;

use crate::reading::periods::{days_between, moved};
use base_writing::format::rounded;

/// What one hour of one day of the week adds up to.
#[derive(Clone, Copy, Default)]
pub(super) struct Slot {
    pub(super) messages: f64,
    pub(super) voice: f64,
    pub(super) active: f64,
    pub(super) joins: f64,
    pub(super) leaves: f64,
}

pub(super) type Grid = [[Slot; 24]; 7];

/// A list written as an object whose keys are its places, from "0".
pub(super) struct Numbered<T>(Vec<T>);

impl<T: Serialize> Serialize for Numbered<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().enumerate())
    }
}

/// What an hour of a day of the week usually sees.
#[derive(Serialize)]
pub(super) struct UsualHour {
    pub(super) messages: i64,
    pub(super) voice: i64,
    pub(super) active: i64,
    pub(super) joins: f64,
    pub(super) leaves: f64,
    pub(super) net: f64,
}

/// By day of the week, Sunday first, then by hour.
pub(super) type ShownGrid = Numbered<Numbered<UsualHour>>;

#[derive(Serialize)]
pub(super) struct ComparedGrids {
    pub(super) current: ShownGrid,
    pub(super) previous: ShownGrid,
    pub(super) timezone: &'static str,
    pub(super) range: ComparedRange,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ComparedRange {
    pub(super) start: String,
    pub(super) end: String,
    pub(super) prev_start: String,
    pub(super) prev_end: String,
}

/// From Sunday, 0.
pub(super) fn weekday_of(day: NaiveDate) -> usize {
    day.weekday().num_days_from_sunday() as usize
}

/// What `grid` added up from `start` to `end`, for a usual day.
pub(super) fn usual_grid(grid: &Grid, start: NaiveDate, end: NaiveDate) -> ShownGrid {
    // How many of each day of the week the period holds.
    let mut same_weekdays = [0_u32; 7];
    for index in 0..days_between(start, end).max(0) {
        same_weekdays[weekday_of(moved(start, index))] += 1;
    }
    let one_decimal = |number: f64| rounded(number * 10.0) / 10.0;
    let days = grid.iter().zip(same_weekdays).map(|(hours, among)| {
        let among = f64::from(among.max(1));
        let hours = hours.iter().map(|slot| {
            let joins = one_decimal(slot.joins / among);
            let leaves = one_decimal(slot.leaves / among);
            UsualHour {
                messages: rounded(slot.messages / among) as i64,
                voice: rounded(slot.voice / among) as i64,
                active: rounded(slot.active / among) as i64,
                joins,
                leaves,
                net: one_decimal(joins - leaves),
            }
        });
        Numbered(hours.collect())
    });
    Numbered(days.collect())
}
