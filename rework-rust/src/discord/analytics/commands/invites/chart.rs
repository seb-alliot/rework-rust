//! The invitations made each day, as a line of bars.
use runique::{
    chrono::{NaiveDate, TimeDelta},
    prelude::NaiveDateTime,
};

use base_database::db::now;
use discord_shared::{language::said_with, sending::calls::CommandCall};

pub const DAYS: i64 = 15;

/// A bar for each day, today last, then how many were made in all.
pub fn chart(call: &CommandCall, made: &[(NaiveDateTime, bool)]) -> String {
    let today = now().date();
    let first = today - TimeDelta::days(DAYS - 1);
    let shown = |day: NaiveDate| (first..=today).contains(&day);
    let made: Vec<(NaiveDate, bool)> = made
        .iter()
        .map(|(at, is_gone)| (at.date(), *is_gone))
        .filter(|(day, _)| shown(*day))
        .collect();
    let days = first.iter_days().take(DAYS as usize);
    let by_day: Vec<usize> = days
        .map(|day| made.iter().filter(|(made_on, _)| *made_on == day).count())
        .collect();
    let created = made.len().to_string();
    let deleted = made
        .iter()
        .filter(|(_, is_gone)| *is_gone)
        .count()
        .to_string();
    let values = [("created", created.as_str()), ("deleted", deleted.as_str())];
    let total = said_with(call.lang, "inv_overview_chart_value", &values);
    format!("`{}`\n{total}", bars(&by_day))
}

fn bars(values: &[usize]) -> String {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

    let most = values.iter().copied().max().unwrap_or(0).max(1);
    let bars = values.iter().map(|value| {
        let height = (value * BARS.len()).div_ceil(most);
        BARS[height.saturating_sub(1)]
    });
    bars.collect()
}
