//! The week drawn hour by hour.
use std::collections::HashMap;

use runique::prelude::*;

use super::{Bar, HOUR_BAR, Slot};
use tools::writing::translated_texts::{decimal, text};

/// Monday first; the bot counts the days from Sunday, 0.
pub(super) const ORDER: [usize; 7] = [1, 2, 3, 4, 5, 6, 0];

pub(super) const HOURS: usize = 24;

pub(super) const DAYS: [&str; 7] = [
    "anx_rep_day_0",
    "anx_rep_day_1",
    "anx_rep_day_2",
    "anx_rep_day_3",
    "anx_rep_day_4",
    "anx_rep_day_5",
    "anx_rep_day_6",
];

pub(super) const SHORT_DAYS: [&str; 7] = [
    "anx_day_sun",
    "anx_day_mon",
    "anx_day_tue",
    "anx_day_wed",
    "anx_day_thu",
    "anx_day_fri",
    "anx_day_sat",
];

pub(super) type Grid = HashMap<String, HashMap<String, HashMap<String, f64>>>;

#[derive(Serialize)]
pub(super) struct Table {
    rows: Vec<Row>,
    hour_totals: Vec<Bar>,
    /// Red for less, blue for more: the legend says so.
    is_diverging: bool,
    legend: Vec<String>,
    /// The period it is compared with.
    against: Option<String>,
}

#[derive(Serialize)]
struct Row {
    day: String,
    cells: Vec<Cell>,
    total: String,
    bar: Bar,
}

#[derive(Serialize)]
struct Cell {
    style: String,
    title: String,
    value: Option<String>,
}

/// The grid of `slots`, signed and in two colours when `is_diverging`.
pub(super) fn table(slots: &[Slot], is_diverging: bool, against: Option<String>) -> Table {
    let shown = |value: f64| {
        if is_diverging {
            signed(value)
        } else {
            rounded_value(value)
        }
    };
    let color = |value: f64| {
        if is_diverging && value < 0.0 {
            "var(--series-2)"
        } else {
            "var(--series-1)"
        }
    };
    let highest = largest(slots.iter().map(|slot| slot.value));
    // The slots come day by day, in `ORDER`.
    let days = || ORDER.iter().zip(slots.chunks(HOURS));
    let day_totals: Vec<f64> = days()
        .map(|(_, slots)| slots.iter().map(|slot| slot.value).sum())
        .collect();
    let hour_totals = hour_totals(slots);
    let highest_day = largest(day_totals.iter().copied());
    let highest_hour = largest(hour_totals.iter().copied());
    let rows = days()
        .zip(&day_totals)
        .map(|((&day, slots), &total)| {
            let name = text(DAYS[day]);
            Row {
                day: text(SHORT_DAYS[day]),
                cells: slots
                    .iter()
                    .map(|slot| {
                        let value = shown(slot.value);
                        Cell {
                            style: cell_style(slot.value, highest, is_diverging),
                            title: format!(
                                "{name} {} h – {} h : {value}",
                                slot.hour,
                                slot.hour + 1,
                            ),
                            value: (slot.value.abs() >= 0.5).then_some(value),
                        }
                    })
                    .collect(),
                total: shown(total),
                bar: Bar {
                    title: None,
                    size: (total.abs() / highest_day * 100.0).round(),
                    color: color(total),
                },
            }
        })
        .collect();
    let legend = match (is_diverging, against.is_some()) {
        (true, true) => vec![
            text("anx_hm_less"),
            text("anx_hm_neutral"),
            text("anx_hm_more"),
        ],
        (true, false) => vec![
            text("anx_hm_net_loss"),
            text("anx_hm_neutral"),
            text("anx_hm_net_gain"),
        ],
        _ => vec![text("anx_hm_low"), text("anx_hm_high")],
    };
    Table {
        rows,
        hour_totals: hour_totals
            .iter()
            .enumerate()
            .map(|(hour, &total)| Bar {
                title: Some(format!("{hour} h : {}", rounded_value(total))),
                size: (total.abs() / highest_hour * HOUR_BAR).round().max(2.0),
                color: color(total),
            })
            .collect(),
        is_diverging,
        legend,
        against,
    }
}

/// What each hour counts over the week.
pub(super) fn hour_totals(slots: &[Slot]) -> Vec<f64> {
    (0..HOURS)
        .map(|hour| {
            let of_hour = slots.iter().skip(hour).step_by(HOURS);
            of_hour.map(|slot| slot.value).sum()
        })
        .collect()
}

/// The largest of `values`, their sign apart; never zero, it divides.
fn largest(values: impl Iterator<Item = f64>) -> f64 {
    values.map(f64::abs).fold(0.0001, f64::max)
}

/// The colour of a slot, stronger as it nears the largest.
fn cell_style(value: f64, highest: f64, is_diverging: bool) -> String {
    if value.abs() < 0.05 {
        return String::new();
    }
    let share = (value.abs() / highest).min(1.0);
    let strength = (10.0 + share * 80.0).round();
    let hue = if is_diverging && value < 0.0 {
        "var(--series-2)"
    } else {
        "var(--series-1)"
    };
    let ink = if strength > 55.0 { " color: #fff;" } else { "" };
    format!(
        "background: color-mix(in srgb, {hue} {strength}%, var(--surface-container-lowest));{ink}"
    )
}

/// Tenths below ten, whole numbers above.
pub(super) fn rounded_value(value: f64) -> String {
    if value.abs() < 10.0 {
        decimal((value * 10.0).round() / 10.0, 1)
    } else {
        decimal(value.round(), 0)
    }
}

fn signed(value: f64) -> String {
    format!(
        "{}{}",
        if value > 0.0 { "+" } else { "" },
        rounded_value(value)
    )
}
