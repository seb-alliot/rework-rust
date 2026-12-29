//! The planning as a month.
use runique::chrono::Datelike;
use runique::prelude::*;

use super::{DAYS_PER_WEEK, Scene, blocks::Block, days_shown};
use crate::{
    address::View,
    clock::{long_day, short_weekday},
};
use tools::writing::translated_texts::text_with;

/// What a day of the month lists before `+3`.
const MOST_IN_MONTH: usize = 4;

#[derive(Serialize)]
pub struct Month<'a> {
    weekdays: Vec<String>,
    days: Vec<MonthDay<'a>>,
}

#[derive(Serialize)]
struct MonthDay<'a> {
    key: String,
    number: u32,
    label: String,
    href: String,
    is_today: bool,
    /// Of the month before or after.
    is_out: bool,
    blocks: Vec<Block<'a>>,
    more: Option<String>,
}

impl<'a> Scene<'a> {
    pub fn month(&self) -> Month<'a> {
        let month = self.address.day.month();
        let days = days_shown(View::Month, self.address.day);
        Month {
            weekdays: days
                .iter()
                .take(DAYS_PER_WEEK as usize)
                .map(|day| short_weekday(*day))
                .collect(),
            days: days
                .into_iter()
                .map(|day| {
                    let shown = self.on(day);
                    let left = shown.len().saturating_sub(MOST_IN_MONTH);
                    MonthDay {
                        key: day.to_string(),
                        number: day.day(),
                        label: long_day(day),
                        href: self
                            .address
                            .with(&[("view", "week"), ("date", &day.to_string())]),
                        is_today: day == self.clock.today(),
                        is_out: day.month() != month,
                        blocks: shown
                            .iter()
                            .take(MOST_IN_MONTH)
                            .map(|(item, is_request)| self.block(item, *is_request, String::new()))
                            .collect(),
                        more: (left > 0)
                            .then(|| text_with("cal_more", &[("n", &left.to_string())])),
                    }
                })
                .collect(),
        }
    }
}
