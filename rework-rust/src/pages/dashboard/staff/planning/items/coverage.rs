//! The days when too much of the staff is away.
use chrono::{NaiveDate, TimeDelta};

use super::{Item, Source, is_on_day, layers::Layer};
use crate::{
    answer::Extras,
    clock::{Clock, MINUTES_PER_DAY},
};
use pages_core::dashboard::shared::writing::translated_texts::text_with;

/// The absents worth a warning: this share of the staff, and this many at least.
const FEWEST_ABSENTS: usize = 2;

const STAFF_BY_WARNING: usize = 4;

/// How many absents make a day worth a warning.
pub fn coverage_threshold(staff: usize) -> usize {
    staff.div_ceil(STAFF_BY_WARNING).max(FEWEST_ABSENTS)
}

pub(super) fn coverage<'a>(
    extras: &Extras,
    day: NaiveDate,
    threshold: usize,
    clock: &Clock,
) -> Option<Item<'a>> {
    let mut names: Vec<String> = extras
        .team_absences
        .iter()
        .filter(|absence| is_on_day(absence.start, absence.end, day, clock))
        .map(|absence| absence.staff_name.clone())
        .collect();
    names.sort_unstable();
    names.dedup();
    if names.len() < threshold {
        return None;
    }
    let start = clock.midnight(day);
    Some(Item {
        layer: Layer::Coverage,
        id: day.to_string(),
        title: text_with(
            "planning_coverage_title",
            &[("count", &names.len().to_string())],
        ),
        who: None,
        start,
        end: start + TimeDelta::minutes(MINUTES_PER_DAY - 1),
        is_whole_day: true,
        owners: Vec::new(),
        source: Source::Coverage(names),
    })
}
