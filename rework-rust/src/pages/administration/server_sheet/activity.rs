//! Where, when and how the server writes.
use chrono::Offset;
use runique::{prelude::*, translation::current_lang};

use super::{
    answer::{Content, Sheet},
    overview::flow,
};
use crate::pages::{
    administration::figures::{Bars, Ranked, ZONE, compact, share, voice},
    dashboard::shared::{
        charts::Chart,
        translated_texts::{counted, number, text, text_with},
    },
};

const LINES: usize = 10;
const EMPTY: &str = "cns_nothing_measured_list";
const HOURS: usize = 24;
/// How many hours apart those written under the grid are.
const NAMED_HOURS: usize = 6;
const SECONDS_PER_HOUR: f64 = 3600.0;
/// The faintest slot with something in it.
const FAINTEST: f64 = 0.12;
/// Monday first, as the bot gives them.
const DAYS: [&str; 7] = [
    "anx_day_mon",
    "anx_day_tue",
    "anx_day_wed",
    "anx_day_thu",
    "anx_day_fri",
    "anx_day_sat",
    "anx_day_sun",
];

#[derive(Serialize)]
pub struct Activity {
    channels: Bars,
    categories: Bars,
    flow: Option<Chart>,
    heat: Option<Heat>,
    content: Option<Mix>,
}

/// `components/admin/heatmap.html`.
#[derive(Serialize)]
pub struct Heat {
    days: Vec<HeatDay>,
    hours: Vec<String>,
    /// The busiest hour, if any message was counted.
    peak: String,
    /// Drawn here at the time of `ZONE`, until `local_hours.js` draws it at the
    /// browser's.
    drawn_from: Local,
}

/// What the script draws the grid from.
#[derive(Serialize)]
struct Local {
    /// In hours of UTC.
    grid: Vec<Vec<f64>>,
    days: Vec<String>,
    /// The same inside a sentence.
    said_days: Vec<String>,
    hour: String,
    slot: String,
    peak: String,
}

/// `lun` in a French sentence, `Mon` in an English one.
fn said_day(day: &str) -> String {
    let day = text(day);
    if current_lang().code() == "fr" {
        day.to_lowercase()
    } else {
        day
    }
}

#[derive(Serialize)]
struct HeatDay {
    label: String,
    cells: Vec<Cell>,
}

#[derive(Serialize)]
struct Cell {
    level: f64,
    title: String,
}

/// `components/admin/content_mix.html`.
#[derive(Serialize)]
pub struct Mix {
    is_empty: bool,
    types: Vec<Kind>,
    habits: Vec<Habit>,
}

#[derive(Serialize)]
struct Kind {
    label: String,
    percent: f64,
    percent_label: String,
}

#[derive(Serialize)]
struct Habit {
    label: String,
    percent_label: String,
    value_label: String,
}

impl Activity {
    pub fn of(sheet: &Sheet) -> Self {
        let channels = sheet.channels.iter().map(|channel| {
            let name = channel.name.clone();
            let name = name.unwrap_or_else(|| text("cns_channel_deleted"));
            Ranked::new(format!("#{name}"), channel.messages)
                .sub(channel.category_name.clone().unwrap_or_default())
        });
        let categories = sheet.categories.iter().map(|category| {
            let name = category.name.clone();
            let channels = counted(category.channels, "cns_channel_one", "cns_channel_many");
            let about = if category.voice_minutes > 0.0 {
                let time = voice(category.voice_minutes);
                format!(
                    "{channels} · {}",
                    text_with("cns_voice_time", &[("time", &time)])
                )
            } else {
                channels
            };
            Ranked::new(
                name.unwrap_or_else(|| text("cns_no_category")),
                category.messages,
            )
            .sub(about)
        });
        Self {
            channels: Bars::written(channels.collect(), EMPTY, LINES, compact),
            categories: Bars::written(categories.collect(), EMPTY, LINES, compact),
            flow: flow(&sheet.series),
            heat: sheet.heat.as_deref().map(Heat::of),
            content: sheet.content.as_ref().map(Mix::of),
        }
    }
}

impl Heat {
    /// `grid`: a line for each day, in hours of UTC.
    pub fn of(grid: &[Vec<f64>]) -> Self {
        let offset = Utc::now().with_timezone(&ZONE).offset().fix();
        let offset = (f64::from(offset.local_minus_utc()) / SECONDS_PER_HOUR).round() as i64;
        let mut local = [[0.0_f64; HOURS]; DAYS.len()];
        for (day, hours) in grid.iter().enumerate() {
            for (hour, count) in hours.iter().enumerate() {
                let moved = hour as i64 + offset;
                let day = day as i64 + moved.div_euclid(HOURS as i64);
                let day = day.rem_euclid(DAYS.len() as i64) as usize;
                local[day][moved.rem_euclid(HOURS as i64) as usize] += count;
            }
        }
        let highest = local.iter().flatten().copied().fold(1.0, f64::max);
        let mut busiest = (0.0, 0, 0);
        for (day, hours) in local.iter().enumerate() {
            for (hour, count) in hours.iter().enumerate() {
                if *count > busiest.0 {
                    busiest = (*count, day, hour);
                }
            }
        }
        let (count, day, hour) = busiest;
        Self {
            days: local
                .iter()
                .zip(DAYS)
                .map(|(hours, day)| HeatDay::of(&text(day), hours, highest))
                .collect(),
            hours: (0..HOURS)
                .map(|hour| {
                    if hour % NAMED_HOURS == 0 {
                        named_hour(hour)
                    } else {
                        String::new()
                    }
                })
                .collect(),
            peak: if count > 0.0 {
                text_with(
                    "cns_heat_peak",
                    &[("day", &said_day(DAYS[day])), ("hour", &named_hour(hour))],
                )
            } else {
                String::new()
            },
            drawn_from: Local {
                grid: grid.to_vec(),
                days: DAYS.iter().map(|day| text(day)).collect(),
                said_days: DAYS.iter().map(|day| said_day(day)).collect(),
                hour: text("cns_hour"),
                slot: text("cns_heat_slot"),
                peak: text("cns_heat_peak"),
            },
        }
    }
}

fn named_hour(hour: usize) -> String {
    text_with("cns_hour", &[("n", &hour.to_string())])
}

impl HeatDay {
    fn of(day: &str, hours: &[f64], highest: f64) -> Self {
        let cells = hours.iter().enumerate().map(|(hour, count)| Cell {
            level: if *count > 0.0 {
                FAINTEST + (1.0 - FAINTEST) * count / highest
            } else {
                0.0
            },
            title: text_with(
                "cns_heat_slot",
                &[
                    ("day", day),
                    ("hour", &named_hour(hour)),
                    ("n", &number(*count as i64)),
                ],
            ),
        });
        Self {
            label: day.to_string(),
            cells: cells.collect(),
        }
    }
}

impl Mix {
    pub fn of(content: &Content) -> Self {
        let mut types = [
            ("cns_type_text", content.type_text),
            ("cns_type_image", content.type_image),
            ("cns_type_gif", content.type_gif),
            ("cns_type_video", content.type_video),
            ("cns_type_sticker", content.type_sticker),
            ("cns_type_file", content.type_file),
            ("cns_type_voice", content.type_voice),
            ("cns_type_poll", content.type_poll),
        ];
        types.sort_by(|(_, one), (_, other)| other.total_cmp(one));
        let highest = types[0].1.max(1.0);
        let habits = [
            ("cns_habit_reply", content.style_reply),
            ("cns_habit_mention", content.style_mention),
            ("cns_habit_link", content.with_link),
            ("cns_habit_emoji", content.with_emoji),
            ("cns_habit_thread", content.style_thread),
            ("cns_habit_long", content.len_long),
            ("cns_habit_short", content.len_short),
        ];
        Self {
            is_empty: content.messages == 0.0,
            types: types
                .into_iter()
                .filter(|(_, count)| *count > 0.0)
                .map(|(label, count)| Kind {
                    label: text(label),
                    percent: count / highest * 100.0,
                    percent_label: share(count, content.messages, 0),
                })
                .collect(),
            habits: habits
                .into_iter()
                .map(|(label, count)| Habit {
                    label: text(label),
                    percent_label: share(count, content.messages, 0),
                    value_label: compact(count),
                })
                .collect(),
        }
    }
}
