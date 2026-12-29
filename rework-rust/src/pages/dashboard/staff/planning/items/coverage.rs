//! The days when too much of the staff is away.
use runique::chrono::{NaiveDate, TimeDelta};

use super::{DayBounds, Item, Source, layers::Layer};
use crate::{
    answer::Extras,
    clock::{Clock, MINUTES_PER_DAY},
};
use tools::writing::translated_texts::text_with;

/// The absents worth a warning: this share of the staff, and this many at least.
const FEWEST_ABSENTS: usize = 2;

const STAFF_BY_WARNING: usize = 4;

/// How many absents make a day worth a warning.
pub fn coverage_threshold(staff: usize) -> usize {
    staff.div_ceil(STAFF_BY_WARNING).max(FEWEST_ABSENTS)
}

pub(super) fn coverage<'a>(
    extras: &'a Extras,
    day: NaiveDate,
    threshold: usize,
    clock: &Clock,
) -> Option<Item<'a>> {
    let whole = DayBounds::of(day, clock);
    let mut names: Vec<&str> = extras
        .team_absences
        .iter()
        .filter(|absence| whole.hold(absence.start, absence.end))
        .map(|absence| absence.staff_name.as_str())
        .collect();
    names.sort_unstable();
    names.dedup();
    if names.len() < threshold {
        return None;
    }
    let start = whole.from;
    Some(Item {
        layer: Layer::Coverage,
        id: day.to_string().into(),
        title: text_with(
            "planning_coverage_title",
            &[("count", &names.len().to_string())],
        )
        .into(),
        who: None,
        start,
        end: start + TimeDelta::minutes(MINUTES_PER_DAY - 1),
        is_whole_day: true,
        owners: Vec::new(),
        source: Source::Coverage(names),
    })
}
