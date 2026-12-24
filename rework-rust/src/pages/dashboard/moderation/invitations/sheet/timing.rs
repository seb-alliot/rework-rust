//! When the members come.
use runique::prelude::*;

use super::views::bars;
use crate::saved::Details;
use pages_core::dashboard::shared::{
    figures::charts::Chart,
    writing::translated_texts::{short_day, text, text_with},
};

const WEEKDAYS: [&str; 7] = [
    "d7_inv_day_mon",
    "d7_inv_day_tue",
    "d7_inv_day_wed",
    "d7_inv_day_thu",
    "d7_inv_day_fri",
    "d7_inv_day_sat",
    "d7_inv_day_sun",
];

#[derive(Serialize)]
pub(super) struct TimingView {
    cumulative: Option<Chart>,
    hourly: Option<Chart>,
    weekday: Option<Chart>,
    peak_hour: Option<String>,
    peak_weekday: Option<String>,
}

pub(super) fn timing(details: &Details) -> Option<TimingView> {
    let t = details.timing.as_ref()?;
    let weekdays: Vec<String> = WEEKDAYS.iter().map(|day| text(day)).collect();
    Some(TimingView {
        cumulative: (!t.cumulative.is_empty()).then(|| {
            bars(
                t.labels.iter().map(|key| short_day(key)).collect(),
                &t.cumulative,
                "d7_inv_cumulative",
                "var(--series-1)",
                false,
            )
        }),
        hourly: (!t.hourly.is_empty()).then(|| {
            bars(
                (0..t.hourly.len())
                    .map(|hour| format!("{hour:02}h"))
                    .collect(),
                &t.hourly,
                "d7_inv_arrivals",
                "var(--series-1)",
                true,
            )
        }),
        weekday: (!t.weekday.is_empty()).then(|| {
            bars(
                weekdays.clone(),
                &t.weekday,
                "d7_inv_arrivals",
                "var(--series-2)",
                true,
            )
        }),
        peak_hour: t
            .peak_hour
            .map(|hour| text_with("d7_inv_peak_hour", &[("hour", &format!("{hour:02}"))])),
        peak_weekday: t
            .peak_weekday
            .and_then(|at| weekdays.get(at))
            .map(|day| text_with("d7_inv_peak_weekday", &[("day", day)])),
    })
}
