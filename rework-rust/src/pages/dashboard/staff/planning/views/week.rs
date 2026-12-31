//! The week and its hours.
use runique::{
    chrono::{Datelike, NaiveDate, NaiveTime},
    prelude::*,
};

use super::{Scene, blocks::Block, days_shown, percent};
use crate::{
    address::View,
    clock::{MINUTES_PER_DAY, is_weekend, long_day, short_weekday},
    items::{DayBounds, Item},
};
use tools::writing::translated_texts::text_with;

/// The least room a block takes: its title has to fit.
pub(super) const SHORTEST_BLOCK: i64 = 20;

/// When a thing added to a day starts, until its form says otherwise.
pub(super) const USUAL_START: NaiveTime = NaiveTime::from_hms_opt(9, 0, 0).unwrap();

/// A day of the week above the phones' views.
#[derive(Serialize)]
pub struct StripDay {
    weekday: String,
    number: u32,
    pub(super) label: String,
    href: String,
    is_today: bool,
    is_shown: bool,
    has_items: bool,
}

#[derive(Serialize)]
pub struct Week<'a> {
    columns: String,
    days: Vec<Day<'a>>,
    band: Vec<Block<'a>>,
    hours: Vec<Hour>,
}

#[derive(Serialize)]
pub(super) struct Day<'a> {
    /// `2026-12-21`, for the script.
    pub(super) key: String,
    weekday: String,
    number: String,
    pub(super) label: String,
    is_today: bool,
    add: String,
    team: String,
    blocks: Vec<Block<'a>>,
    /// Where the present time is.
    pub(super) now: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Hour {
    pub(super) label: String,
    pub(super) style: String,
}

pub(super) fn hour_label(hour: i64) -> String {
    format!("{hour:02}:00")
}

/// Side by side what is at the same time: for each span, sorted by start, its
/// lane and how many there are where it is.
pub(super) fn lanes(spans: &[(i64, i64)]) -> Vec<(usize, usize)> {
    let mut placed: Vec<(usize, usize)> = Vec::with_capacity(spans.len());
    let mut ends: Vec<i64> = Vec::new();
    let mut group = 0;
    for (index, (start, end)) in spans.iter().enumerate() {
        if ends.iter().all(|busy_until| busy_until <= start) {
            share(&mut placed[group..], ends.len());
            group = index;
            ends.clear();
        }
        let free = ends.iter().position(|busy_until| busy_until <= start);
        let lane = free.unwrap_or(ends.len());
        if lane == ends.len() {
            ends.push(*end);
        } else {
            ends[lane] = *end;
        }
        placed.push((lane, 1));
    }
    share(&mut placed[group..], ends.len());
    placed
}

fn share(group: &mut [(usize, usize)], count: usize) {
    for (_, lanes) in group {
        *lanes = count;
    }
}

impl<'a> Scene<'a> {
    pub fn week(&self) -> Week<'a> {
        let mut days = days_shown(View::Week, self.address.day);
        if self.address.view == View::Day {
            days = vec![self.address.day];
        }
        let is_free = |day: &NaiveDate| self.is_free(*day) && *day != self.clock.today();
        if !self.keeps_weekend
            && days.len() > 1
            && days.iter().filter(|day| is_weekend(**day)).all(is_free)
        {
            days.retain(|day| !is_weekend(*day));
        }
        Week {
            columns: format!("--days: {}", days.len()),
            band: self.band(&days),
            hours: (1..24)
                .map(|hour| Hour {
                    label: hour_label(hour),
                    style: format!("--at: {:.3}%", percent(hour, 24)),
                })
                .collect(),
            days: days.iter().map(|day| self.day(*day)).collect(),
        }
    }

    pub(super) fn day(&self, day: NaiveDate) -> Day<'a> {
        let clock = &self.clock;
        let timed: Vec<_> = self
            .on(day)
            .into_iter()
            .filter(|(item, _)| !item.is_long())
            .map(|(item, is_request)| (item, is_request, self.span(item, day)))
            .collect();
        let is_today = day == clock.today();
        Day {
            key: day.to_string(),
            weekday: short_weekday(day),
            number: day.day().to_string(),
            label: long_day(day),
            is_today,
            add: self.adding(day, "meeting", ""),
            team: self
                .address
                .with(&[("view", "team"), ("date", &day.to_string())]),
            blocks: self.side_by_side(&timed, |(start, end), lane, count| {
                format!(
                    "--top: {:.3}%; --height: {:.3}%; --left: {:.3}%; --width: {:.3}%",
                    percent(start, MINUTES_PER_DAY),
                    percent(end - start, MINUTES_PER_DAY),
                    percent(lane as i64, count as i64),
                    percent(1, count as i64),
                )
            }),
            now: is_today.then(|| {
                let at = percent(clock.minutes(&clock.now), MINUTES_PER_DAY);
                format!("--at: {at:.3}%")
            }),
        }
    }

    /// The blocks of a day, each saying what it is at the same time as.
    pub(super) fn side_by_side(
        &self,
        timed: &[(&Item<'a>, bool, (i64, i64))],
        place: impl Fn((i64, i64), usize, usize) -> String,
    ) -> Vec<Block<'a>> {
        let spans: Vec<_> = timed.iter().map(|(.., span)| *span).collect();
        timed
            .iter()
            .zip(lanes(&spans))
            .enumerate()
            .map(|(index, ((item, is_request, span), (lane, count)))| {
                let mut block = self.block(item, *is_request, place(*span, lane, count));
                block.span = Some(*span);
                // Its bar has no hour of its own.
                block.moves = block.moves.filter(|_| !item.is_long());
                let clashing: Vec<_> = timed
                    .iter()
                    .enumerate()
                    .filter(|(other, (.., (start, end)))| {
                        *other != index && *start < span.1 && *end > span.0
                    })
                    .map(|(_, (item, ..))| &*item.title)
                    .collect();
                if !clashing.is_empty() {
                    let clash = text_with("pln_b_clash", &[("titles", &clashing.join(", "))]);
                    block.hint = format!("{}\n{clash}", block.hint);
                }
                block
            })
            .collect()
    }

    /// What lasts a day or more, in bars above the hours.
    fn band(&self, days: &[NaiveDate]) -> Vec<Block<'a>> {
        let bounds = days.iter().map(|day| DayBounds::of(*day, &self.clock));
        let bounds: Vec<_> = bounds.collect();
        let mut long: Vec<_> = self
            .drawn()
            .filter(|(item, _)| item.is_long())
            .filter_map(|(item, is_request)| {
                let covered = |day: &DayBounds| item.covers(day);
                let first = bounds.iter().position(covered)?;
                let last = bounds.iter().rposition(covered)?;
                Some((first, last, item, is_request))
            })
            .collect();
        long.sort_by_key(|(first, last, ..)| (*first, std::cmp::Reverse(*last)));
        // The last day taken in each row.
        let mut rows: Vec<usize> = Vec::new();
        long.into_iter()
            .map(|(first, last, item, is_request)| {
                let free = rows.iter().position(|taken| *taken < first);
                let row = free.unwrap_or(rows.len());
                if row == rows.len() {
                    rows.push(last);
                } else {
                    rows[row] = last;
                }
                let style = format!(
                    "--from: {}; --span: {}; --row: {}",
                    first + 1,
                    last - first + 1,
                    row + 1
                );
                let block = self.block(item, is_request, style);
                Block {
                    moves: None,
                    ..block
                }
            })
            .collect()
    }

    pub fn strip(&self) -> Vec<StripDay> {
        days_shown(View::Week, self.address.day)
            .into_iter()
            .map(|day| StripDay {
                weekday: short_weekday(day),
                number: day.day(),
                label: long_day(day),
                href: self.address.at_day(day),
                is_today: day == self.clock.today(),
                is_shown: day == self.address.day,
                has_items: !self.is_free(day),
            })
            .collect()
    }
}
