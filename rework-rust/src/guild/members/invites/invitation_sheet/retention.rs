//! Who stayed among those a link brought, and for how long.
use runique::{
    chrono::TimeDelta,
    prelude::serde_json::{Value, json},
};

use super::{Join, one_decimal, percent};
use base_database::db::now;

const SECONDS_IN_A_DAY: f64 = 86_400.0;

pub(super) fn of(joins: &[Join]) -> Value {
    let stays = joins
        .iter()
        .filter_map(|join| Some(join.left_at? - join.joined_at));
    let left = joins.iter().filter(|join| join.left_at.is_some()).count();
    let mut lifetimes: Vec<f64> = stays
        .filter(|stay| *stay >= TimeDelta::zero())
        .map(|stay| stay.as_seconds_f64() / SECONDS_IN_A_DAY)
        .collect();
    lifetimes.sort_by(f64::total_cmp);
    // Bots, raids and fake accounts leave the day they come.
    let same_day = lifetimes.iter().filter(|days| **days < 1.0).count();
    let average = (!lifetimes.is_empty())
        .then(|| one_decimal(lifetimes.iter().sum::<f64>() / lifetimes.len() as f64));
    let (total, stayed) = (joins.len(), joins.len() - left);
    json!({
        "total": total,
        "stayed": stayed,
        "left": left,
        "retentionPct": percent(stayed, total),
        "survival": {
            "d1": survival(joins, 1),
            "d7": survival(joins, 7),
            "d30": survival(joins, 30),
        },
        "avgLifetimeDays": average,
        "medianLifetimeDays": median(&lifetimes).map(one_decimal),
        "sameDayLeavers": same_day,
        "sameDayLeaversPct": percent(same_day, total),
    })
}

/// How many stayed at least `days`, among those who came long enough ago to tell.
fn survival(joins: &[Join], days: i64) -> Value {
    let (long, now) = (TimeDelta::days(days), now());
    let old_enough: Vec<&Join> = joins
        .iter()
        .filter(|join| now - join.joined_at >= long)
        .collect();
    let stayed = |join: &&&Join| {
        join.left_at
            .is_none_or(|left| left - join.joined_at >= long)
    };
    let survived = old_enough.iter().filter(stayed).count();
    json!({ "rate": percent(survived, old_enough.len()), "eligible": old_enough.len() })
}

fn median(sorted: &[f64]) -> Option<f64> {
    let middle = sorted.len() / 2;
    let upper = *sorted.get(middle)?;
    Some(if sorted.len() % 2 == 1 {
        upper
    } else {
        (sorted[middle - 1] + upper) / 2.0
    })
}
