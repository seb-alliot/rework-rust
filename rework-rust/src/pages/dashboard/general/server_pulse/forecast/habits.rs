//! The server's usual week and day.
use runique::prelude::*;

use super::COUNTS;
use crate::answer::Seasonality;
use pages_core::dashboard::shared::{
    figures::charts::{Chart, Kind, Plot, Series},
    writing::translated_texts::{decimal, text, text_with},
};

/// From Sunday on, as the bot counts them.
const DAYS: [&str; 7] = [
    "pulse_day_0",
    "pulse_day_1",
    "pulse_day_2",
    "pulse_day_3",
    "pulse_day_4",
    "pulse_day_5",
    "pulse_day_6",
];

/// A week as it is read, from Monday on.
const WEEK: [usize; 7] = [1, 2, 3, 4, 5, 6, 0];

/// The names the bot gives the days.
const DAYS_OF_THE_BOT: [&str; 7] = [
    "Dimanche", "Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi",
];

#[derive(Serialize)]
pub(super) struct Habit {
    description: String,
    chart: Chart,
}

pub(super) fn week_of(habits: &Seasonality) -> Habit {
    Habit {
        description: text_with(
            "pulse_weekday_desc",
            &[
                ("busiest", &day_name(&habits.busiest_day)),
                ("quietest", &day_name(&habits.quietest_day)),
            ],
        ),
        chart: bars(
            WEEK.iter().map(|day| text(DAYS[*day])).collect(),
            WEEK.iter()
                .map(|day| habits.weekday_averages.get(*day).copied().unwrap_or(0.0)),
        ),
    }
}

pub(super) fn day_of(habits: &Seasonality) -> Habit {
    let hours = &habits.hourly_averages;
    Habit {
        description: text_with(
            "pulse_hourly_desc",
            &[
                ("busiest", &habits.busiest_hour.to_string()),
                ("quietest", &habits.quietest_hour.to_string()),
            ],
        ),
        chart: bars(
            (0..hours.len()).map(|hour| format!("{hour}h")).collect(),
            hours.iter().copied(),
        ),
    }
}

fn bars(names: Vec<String>, values: impl Iterator<Item = f64>) -> Chart {
    Plot {
        color: COUNTS,
        names,
        series: vec![Series {
            label: text("pulse_trend_messages"),
            kind: Kind::Main,
            values: values.map(Some).collect(),
        }],
        range: None,
        has_bars: true,
        written: &|value| decimal(value, 0),
    }
    .draw()
}

/// The bot names the days in French: here in the member's language.
fn day_name(name: &str) -> String {
    DAYS_OF_THE_BOT
        .iter()
        .position(|known| *known == name)
        .map_or_else(|| name.to_string(), |day| text(DAYS[day]))
}
