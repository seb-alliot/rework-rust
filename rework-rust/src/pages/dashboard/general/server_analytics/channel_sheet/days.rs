//! What happens in the channel day by day and hour by hour: the curve, the grid of
//! the week and the table of the days.
use chrono_tz::Tz;
use runique::prelude::*;

use super::answer::{Activity, Day, Heatmap};
use crate::{
    drawing::{
        chart_card::{Card, Metric, SERIES, relative_delta, written_minutes, written_number},
        time_series::Aggregate,
    },
    member_views::member_curve::ChartCard,
    tools::filters::{Asked, Settings},
};
use pages_core::dashboard::shared::writing::{
    local_dates::{LocalDate, Written},
    translated_texts::{text, text_with},
};

/// Monday first, as the bot gives the grid.
const DAYS: [&str; 7] = [
    "chd_day_mon",
    "chd_day_tue",
    "chd_day_wed",
    "chd_day_thu",
    "chd_day_fri",
    "chd_day_sat",
    "chd_day_sun",
];
/// The least a slot with messages is colored, and the most any is.
const FAINTEST: f64 = 0.12;
const STRONGEST: f64 = 85.0;
/// One hour out of these many is written above the grid.
const HOURS_WRITTEN: usize = 3;

/// A measure of the days, and how the days of the period add up.
struct Measured {
    id: &'static str,
    label: &'static str,
    color: &'static str,
    format: fn(f64) -> String,
    aggregate: Aggregate,
    read: fn(&Day) -> f64,
}

const MEASURES: [Measured; 3] = [
    Measured {
        id: "messages",
        label: "chd_metric_messages",
        color: SERIES[0],
        format: written_number,
        aggregate: Aggregate::Sum,
        read: |day| day.messages,
    },
    // Counted by day: their sum would mean nothing, their average does.
    Measured {
        id: "uniqueAuthors",
        label: "chd_metric_authors",
        color: SERIES[1],
        format: written_number,
        aggregate: Aggregate::Average,
        read: |day| day.unique_authors,
    },
    Measured {
        id: "voiceMinutes",
        label: "chd_metric_voice",
        color: SERIES[2],
        format: written_minutes,
        aggregate: Aggregate::Sum,
        read: |day| day.voice_minutes,
    },
];

impl Measured {
    fn metric(self, activity: &Activity) -> Metric {
        let values = |days: &[Day]| days.iter().map(self.read).collect::<Vec<f64>>();
        let whole = |values: &[f64]| {
            let sum: f64 = values.iter().sum();
            match self.aggregate {
                Aggregate::Sum => sum,
                Aggregate::Average => sum / values.len().max(1) as f64,
            }
        };
        let (daily, before) = (values(&activity.daily), values(&activity.previous_daily));
        let total = whole(&daily);
        Metric {
            id: self.id,
            label: text(self.label),
            short: None,
            hint: None,
            color: self.color,
            format: self.format,
            value: (self.format)((total * 10.0).round() / 10.0),
            delta: (!before.is_empty())
                .then(|| relative_delta(total, whole(&before)))
                .flatten(),
            previous: None,
            invert: false,
            aggregate: self.aggregate,
            daily,
            prev_daily: before,
            hourly: None,
            breakdown: None,
            anomaly_key: None,
            forecast: true,
            tag: None,
        }
    }
}

/// `None` when nothing was written nor said there. `kept`: what the address says
/// already that isn't the curve's.
pub fn curve(
    activity: &Activity,
    asked: Asked,
    here: &str,
    kept: Vec<(&'static str, String)>,
) -> Option<ChartCard> {
    let days = &activity.daily;
    if !days
        .iter()
        .any(|day| day.messages > 0.0 || day.voice_minutes > 0.0)
    {
        return None;
    }
    let settings = Settings::elsewhere(asked, here, kept, days.len() as u32);
    Card {
        settings: &settings,
        tab: "",
        metrics: MEASURES
            .into_iter()
            .map(|measure| measure.metric(activity))
            .collect(),
        dates: days.iter().map(|day| day.date_key.clone()).collect(),
        hourly_possible: false,
        anomalies: &[],
        annotations: &[],
        may_annotate: false,
        member_id: "",
        may_delete_any: false,
        forecast_allowed: true,
        here: String::new(),
    }
    .draw(None, None)
}

/// The messages by day of the week and by hour.
#[derive(Serialize)]
pub struct Week {
    description: String,
    peak: Option<String>,
    hours: Vec<String>,
    rows: Vec<WeekDay>,
    /// Said in place of the grid when it has nothing.
    empty: Option<String>,
}

#[derive(Serialize)]
struct WeekDay {
    name: String,
    slots: Vec<Slot>,
}

#[derive(Serialize)]
struct Slot {
    title: String,
    style: String,
}

impl Week {
    pub fn of(heatmap: &Heatmap, zone: &Tz) -> Self {
        let most = heatmap.matrix.iter().flatten().copied().fold(0.0, f64::max);
        let empty = if !heatmap.available {
            Some("chd_logging_required")
        } else {
            (most <= 0.0).then_some("chd_no_data")
        };
        let day_name = |day: usize| DAYS.get(day).map(|name| text(name)).unwrap_or_default();
        Self {
            description: text_with("chd_heatmap_subtitle", &[("tz", zone.name())]),
            peak: heatmap.peak.as_ref().map(|peak| {
                text_with(
                    "chd_heatmap_peak",
                    &[
                        ("day", &day_name(peak.day)),
                        ("hour", &format!("{:02}", peak.hour)),
                        ("count", &written_number(peak.count)),
                    ],
                )
            }),
            hours: (0..24)
                .map(|hour| {
                    if hour % HOURS_WRITTEN == 0 {
                        format!("{hour:02}")
                    } else {
                        String::new()
                    }
                })
                .collect(),
            rows: if empty.is_some() {
                Vec::new()
            } else {
                heatmap
                    .matrix
                    .iter()
                    .enumerate()
                    .map(|(day, counts)| WeekDay {
                        name: day_name(day),
                        slots: counts
                            .iter()
                            .enumerate()
                            .map(|(hour, &count)| Slot {
                                title: text_with(
                                    "chd_heatmap_cell",
                                    &[
                                        ("day", &day_name(day)),
                                        ("hour", &format!("{hour:02}")),
                                        ("count", &written_number(count)),
                                    ],
                                ),
                                style: slot_style(count, most),
                            })
                            .collect(),
                    })
                    .collect()
            },
            empty: empty.map(text),
        }
    }
}

fn slot_style(count: f64, most: f64) -> String {
    if count <= 0.0 {
        return "background: color-mix(in srgb, var(--outline-variant) 25%, transparent);"
            .to_string();
    }
    let strength = ((count / most).max(FAINTEST) * STRONGEST).round();
    format!("background: color-mix(in srgb, var(--primary-color) {strength}%, transparent);")
}

#[derive(Serialize)]
pub struct DayRow {
    date: LocalDate,
    messages: String,
    authors: String,
    voice: String,
}

/// The latest day first.
pub fn day_rows(activity: &Activity, zone: &Tz) -> Vec<DayRow> {
    activity
        .daily
        .iter()
        .rev()
        .map(|day| DayRow {
            date: LocalDate::of_day(&day.date_key, Written::Day, zone),
            messages: written_number(day.messages),
            authors: written_number(day.unique_authors),
            voice: written_minutes(day.voice_minutes),
        })
        .collect()
}
