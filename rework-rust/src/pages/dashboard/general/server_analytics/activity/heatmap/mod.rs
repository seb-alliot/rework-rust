//! The busy hours: a week of days by hours for one measure, as the period has
//! it or as it moved since the period before, with what to make of it. It
//! follows the period alone.
mod grid;

use runique::prelude::*;

use grid::{DAYS, Grid, HOURS, ORDER, SHORT_DAYS, Table, hour_totals, rounded_value, table};
use guild_analytics::activity::activity_heatmap;
use server_analytics_frame::{drawing::chart_card::relative_delta, overview::Ask};
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::measures::{Figure, PageTab},
    writing::translated_texts::{change_in, percent, text, text_with},
};

/// The measures, as the bot names them, and their names.
const METRICS: [(&str, &str); 6] = [
    ("messages", "anx_metric_messages"),
    ("active", "anx_alert_m_active"),
    ("voice", "anx_alert_m_voice"),
    ("joins", "anx_live_joins"),
    ("leaves", "anx_growth_left"),
    ("net", "anx_metric_net_joins"),
];

/// The hours where a quiet slot is worth naming.
const WAKING_HOURS: std::ops::RangeInclusive<usize> = 10..=22;

/// The tallest bar of the hours, in pixels.
const HOUR_BAR: f64 = 28.0;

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

/// `None` when it couldn't be read.
pub async fn load(ask: &Ask<'_>) -> Option<Heatmap> {
    let settings = ask.settings;
    let period = if settings.is_custom() {
        settings.period_query()
    } else {
        format!("days={}", settings.days())
    };
    let path = format!(
        "/analytics/heatmap?{period}&compare=1&tz={}",
        runique::urlencoding::encode(ask.zone.name())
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
    let now = values_of(&answer.current, metric.0);
    let before = values_of(&answer.previous, metric.0);
    let moved = slots(now.iter().zip(&before).map(|(now, before)| now - before));
    let now = slots(now.iter().copied());
    let is_net = metric.0 == "net";
    let week: f64 = now.iter().map(|slot| slot.value).sum();
    let week_before: f64 = before
        .chunks(HOURS)
        .map(|day| day.iter().sum::<f64>())
        .sum();
    let mut best: Vec<&Slot> = now.iter().filter(|slot| slot.value > 0.0).collect();
    best.sort_by(|a, b| b.value.total_cmp(&a.value));
    best.truncate(3);
    let label = text(metric.1);
    let mut week_figure =
        Figure::new("anx_hm_week_total", rounded_value(week)).hint(text("anx_hm_week_total_hint"));
    if settings.compare {
        week_figure = week_figure.since(week, Some(week_before));
    }
    let mut figures = vec![week_figure];
    figures.extend(best_moments(&now, best.first().copied(), &label));
    let advice = (!best.is_empty() && metric.0 != "leaves" && !is_net).then(|| {
        let weeks = settings.compare.then_some((week, week_before));
        advice(&now, &best, weeks)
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

/// `metric` in each slot of the week, day by day in `ORDER`.
fn values_of(grid: &Grid, metric: &str) -> Vec<f64> {
    let hour_keys: Vec<String> = (0..HOURS).map(|hour| hour.to_string()).collect();
    let mut values = Vec::with_capacity(ORDER.len() * HOURS);
    for day in ORDER {
        let hours = grid.get(&day.to_string());
        values.extend(hour_keys.iter().map(|hour| {
            hours
                .and_then(|hours| hours.get(hour))
                .and_then(|cell| cell.get(metric))
                .copied()
                .unwrap_or_default()
        }));
    }
    values
}

fn slots(values: impl Iterator<Item = f64>) -> Vec<Slot> {
    ORDER
        .iter()
        .flat_map(|&day| (0..HOURS).map(move |hour| (day, hour)))
        .zip(values)
        .map(|((day, hour), value)| Slot { day, hour, value })
        .collect()
}

/// The best slot, the best hour of the day, and the share of the weekend.
fn best_moments(now: &[Slot], best: Option<&Slot>, label: &str) -> [Figure; 3] {
    let hour_totals = hour_totals(now);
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
    [
        Figure::new(
            "anx_hm_best_slot",
            best.map_or_else(
                || "–".to_string(),
                |slot| format!("{} {} h", text(SHORT_DAYS[slot.day]), slot.hour),
            ),
        )
        .hint(
            best.map(|slot| format!("{} {}", rounded_value(slot.value), label.to_lowercase()))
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
    ]
}

/// When to publish, when to avoid it, and how the week moved: `weeks` holds the
/// totals of this one and of the one before, when they are compared.
fn advice(now: &[Slot], best: &[&Slot], weeks: Option<(f64, f64)>) -> String {
    let name = |slot: &Slot| format!("{} {} h", text(DAYS[slot.day]), slot.hour);
    let slots: Vec<String> = best.iter().map(|slot| name(slot)).collect();
    let mut said = vec![text_with("anx_hm_advice", &[("slots", &slots.join(", "))])];
    let quiet = now
        .iter()
        .filter(|slot| WAKING_HOURS.contains(&slot.hour))
        .min_by(|a, b| a.value.total_cmp(&b.value));
    if let Some(quiet) = quiet.filter(|quiet| quiet.value >= 0.0) {
        said.push(text_with("anx_hm_quiet", &[("slot", &name(quiet))]));
    }
    if let Some((week, before)) = weeks.filter(|(_, before)| *before > 0.0) {
        let delta = relative_delta(week, before).unwrap_or_default();
        said.push(text_with(
            "anx_hm_vs_previous",
            &[("change", &change_in(delta, "percent", "n"))],
        ));
    }
    said.join("\n")
}
