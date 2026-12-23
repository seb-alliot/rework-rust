//! The busy hours: a week of days by hours for one measure, as the period has
//! it or as it moved since the period before, with what to make of it. It
//! follows the period alone.
use std::collections::HashMap;

use runique::prelude::*;

use super::{chart_card::relative_delta, overview::Ask};
use crate::guild::analytics::activity_heatmap;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::shared::{
    measures::{Figure, PageTab},
    translated_texts::{change_in, decimal, percent, text, text_with},
};

/// Monday first; the bot counts the days from Sunday, 0.
const ORDER: [usize; 7] = [1, 2, 3, 4, 5, 6, 0];
const HOURS: usize = 24;
/// The measures, as the bot names them, and their names.
const METRICS: [(&str, &str); 6] = [
    ("messages", "anx_metric_messages"),
    ("active", "anx_alert_m_active"),
    ("voice", "anx_alert_m_voice"),
    ("joins", "anx_live_joins"),
    ("leaves", "anx_growth_left"),
    ("net", "anx_metric_net_joins"),
];
const DAYS: [&str; 7] = [
    "anx_rep_day_0",
    "anx_rep_day_1",
    "anx_rep_day_2",
    "anx_rep_day_3",
    "anx_rep_day_4",
    "anx_rep_day_5",
    "anx_rep_day_6",
];
const SHORT_DAYS: [&str; 7] = [
    "anx_day_sun",
    "anx_day_mon",
    "anx_day_tue",
    "anx_day_wed",
    "anx_day_thu",
    "anx_day_fri",
    "anx_day_sat",
];
/// The hours where a quiet slot is worth naming.
const WAKING_HOURS: std::ops::RangeInclusive<usize> = 10..=22;
/// The tallest bar of the hours, in pixels.
const HOUR_BAR: f64 = 28.0;

type Grid = HashMap<String, HashMap<String, HashMap<String, f64>>>;

/// What the bot answers to `/analytics/heatmap`.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Answer {
    current: Grid,
    previous: Grid,
    timezone: String,
    range: Range,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Range {
    prev_start: String,
    prev_end: String,
}

/// What `components/analytics/heatmap.html` shows.
#[derive(Serialize)]
pub struct Heatmap {
    figures: Vec<Figure>,
    title: String,
    description: String,
    metrics: Vec<PageTab>,
    hours: Vec<String>,
    /// As the period has it.
    period: Table,
    /// As it moved since the period before.
    change: Table,
    /// One line a sentence.
    advice: Option<String>,
}

#[derive(Serialize)]
struct Table {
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

#[derive(Serialize)]
struct Bar {
    title: Option<String>,
    size: f64,
    color: &'static str,
}

/// One slot of the week.
struct Slot {
    day: usize,
    hour: usize,
    value: f64,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>) -> Option<Heatmap> {
    let settings = ask.settings;
    let period = if settings.is_custom() {
        settings.period_query()
    } else {
        format!("days={}", settings.days())
    };
    let path = format!(
        "/analytics/heatmap?{period}&compare=1&tz={}",
        urlencoding::encode(ask.zone.name())
    );
    let answer = read_answer::<Answer>(async {
        activity_heatmap::read(
            ask.visit.engine(),
            ask.visit.member.clone(),
            query_in(&path)?,
        )
        .await
    })
    .await?;
    let metric = METRICS
        .iter()
        .find(|(id, _)| settings.metric.as_deref() == Some(id))
        .unwrap_or(&METRICS[0]);
    let read = |grid: &Grid, day: usize, hour: usize| {
        grid.get(&day.to_string())
            .and_then(|hours| hours.get(&hour.to_string()))
            .and_then(|cell| cell.get(metric.0))
            .copied()
            .unwrap_or_default()
    };
    let slots = |of: &dyn Fn(usize, usize) -> f64| -> Vec<Slot> {
        ORDER
            .iter()
            .flat_map(|&day| (0..HOURS).map(move |hour| (day, hour)))
            .map(|(day, hour)| Slot {
                day,
                hour,
                value: of(day, hour),
            })
            .collect()
    };
    let now = slots(&|day, hour| read(&answer.current, day, hour));
    let moved =
        slots(&|day, hour| read(&answer.current, day, hour) - read(&answer.previous, day, hour));
    let is_net = metric.0 == "net";
    let week: f64 = now.iter().map(|slot| slot.value).sum();
    let week_before: f64 = ORDER
        .iter()
        .map(|&day| {
            (0..HOURS)
                .map(|hour| read(&answer.previous, day, hour))
                .sum::<f64>()
        })
        .sum();
    let mut best: Vec<&Slot> = now.iter().filter(|slot| slot.value > 0.0).collect();
    best.sort_by(|a, b| b.value.total_cmp(&a.value));
    best.truncate(3);
    let quiet = now
        .iter()
        .filter(|slot| WAKING_HOURS.contains(&slot.hour))
        .min_by(|a, b| a.value.total_cmp(&b.value));
    let hour_totals: Vec<f64> = (0..HOURS)
        .map(|hour| {
            now.iter()
                .filter(|slot| slot.hour == hour)
                .map(|slot| slot.value)
                .sum()
        })
        .collect();
    let highest_hour = hour_totals.iter().copied().fold(f64::MIN, f64::max);
    let best_hour = (highest_hour > 0.0)
        .then(|| hour_totals.iter().position(|&total| total == highest_hour))
        .flatten();
    let positive: f64 = now.iter().map(|slot| slot.value.max(0.0)).sum();
    let weekend: f64 = now
        .iter()
        .filter(|slot| slot.day == 0 || slot.day == 6)
        .map(|slot| slot.value.max(0.0))
        .sum();
    let label = text(metric.1);
    let slot_name = |slot: &Slot| format!("{} {} h", text(DAYS[slot.day]), slot.hour);
    let mut week_figure =
        Figure::new("anx_hm_week_total", written(week)).hint(text("anx_hm_week_total_hint"));
    if settings.compare {
        week_figure = week_figure.since(week, Some(week_before));
    }
    let figures = vec![
        week_figure,
        Figure::new(
            "anx_hm_best_slot",
            best.first().map_or_else(
                || "–".to_string(),
                |slot| format!("{} {} h", text(SHORT_DAYS[slot.day]), slot.hour),
            ),
        )
        .hint(
            best.first()
                .map(|slot| format!("{} {}", written(slot.value), label.to_lowercase()))
                .unwrap_or_default(),
        ),
        Figure::new(
            "anx_hm_best_hour",
            best_hour.map_or_else(|| "–".to_string(), |hour| format!("{hour} h")),
        ),
        Figure::new(
            "anx_hm_weekend",
            if positive > 0.0 {
                percent(weekend / positive * 100.0, 0)
            } else {
                "–".to_string()
            },
        )
        .hint(text("anx_hm_weekend_hint")),
    ];
    let advice = (!best.is_empty() && metric.0 != "leaves" && !is_net).then(|| {
        let slots: Vec<String> = best.iter().map(|slot| slot_name(slot)).collect();
        let mut said = vec![text_with("anx_hm_advice", &[("slots", &slots.join(", "))])];
        if let Some(quiet) = quiet.filter(|quiet| quiet.value >= 0.0) {
            said.push(text_with("anx_hm_quiet", &[("slot", &slot_name(quiet))]));
        }
        if settings.compare && week_before > 0.0 {
            let delta = relative_delta(week, week_before).unwrap_or_default();
            said.push(text_with(
                "anx_hm_vs_previous",
                &[("change", &change_in(delta, "percent", "n"))],
            ));
        }
        said.join("\n")
    });
    let against = text_with(
        "anx_hm_change_vs",
        &[
            ("start", &answer.range.prev_start),
            ("end", &answer.range.prev_end),
        ],
    );
    Some(Heatmap {
        figures,
        title: text_with("anx_hm_title", &[("metric", &label)]),
        description: text_with("anx_hm_desc", &[("tz", &answer.timezone)]),
        metrics: METRICS
            .iter()
            .map(|(id, name)| PageTab {
                label: text(name),
                icon: "",
                href: settings.href("heatmap", &[("metric", Some((*id).to_string()))]),
                active: *id == metric.0,
            })
            .collect(),
        hours: (0..HOURS)
            .map(|hour| {
                if hour % 3 == 0 {
                    format!("{hour}h")
                } else {
                    String::new()
                }
            })
            .collect(),
        period: table(&now, is_net, None),
        change: table(&moved, true, Some(against)),
        advice,
    })
}

/// The grid of `slots`, signed and in two colours when `is_diverging`.
fn table(slots: &[Slot], is_diverging: bool, against: Option<String>) -> Table {
    let shown = |value: f64| {
        if is_diverging {
            signed(value)
        } else {
            written(value)
        }
    };
    let color = |value: f64| {
        if is_diverging && value < 0.0 {
            "var(--series-2)"
        } else {
            "var(--series-1)"
        }
    };
    let highest = slots
        .iter()
        .map(|slot| slot.value.abs())
        .fold(0.0001, f64::max);
    let day_totals: Vec<f64> = ORDER
        .iter()
        .map(|&day| {
            slots
                .iter()
                .filter(|slot| slot.day == day)
                .map(|slot| slot.value)
                .sum()
        })
        .collect();
    let hour_totals: Vec<f64> = (0..HOURS)
        .map(|hour| {
            slots
                .iter()
                .filter(|slot| slot.hour == hour)
                .map(|slot| slot.value)
                .sum()
        })
        .collect();
    let highest_day = day_totals
        .iter()
        .map(|total| total.abs())
        .fold(0.0001, f64::max);
    let highest_hour = hour_totals
        .iter()
        .map(|total| total.abs())
        .fold(0.0001, f64::max);
    let rows = ORDER
        .iter()
        .zip(&day_totals)
        .map(|(&day, &total)| Row {
            day: text(SHORT_DAYS[day]),
            cells: slots
                .iter()
                .filter(|slot| slot.day == day)
                .map(|slot| Cell {
                    style: cell_style(slot.value, highest, is_diverging),
                    title: format!(
                        "{} {} h – {} h : {}",
                        text(DAYS[day]),
                        slot.hour,
                        slot.hour + 1,
                        shown(slot.value)
                    ),
                    value: (slot.value.abs() >= 0.5).then(|| shown(slot.value)),
                })
                .collect(),
            total: shown(total),
            bar: Bar {
                title: None,
                size: (total.abs() / highest_day * 100.0).round(),
                color: color(total),
            },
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
                title: Some(format!("{hour} h : {}", written(total))),
                size: (total.abs() / highest_hour * HOUR_BAR).round().max(2.0),
                color: color(total),
            })
            .collect(),
        is_diverging,
        legend,
        against,
    }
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
fn written(value: f64) -> String {
    if value.abs() < 10.0 {
        decimal((value * 10.0).round() / 10.0, 1)
    } else {
        decimal(value.round(), 0)
    }
}

fn signed(value: f64) -> String {
    format!("{}{}", if value > 0.0 { "+" } else { "" }, written(value))
}
