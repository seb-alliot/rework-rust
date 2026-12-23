//! This week, or this month, against one before. By default the comparison is
//! « to date »: Monday to Wednesday against Monday to Wednesday, not to call a
//! drop because the week isn't over. The figures pick the measure of the
//! curve, which lays the two periods day by day, added up to compare the pace.
//! It keeps its own window of time: the period of the page doesn't touch it.
use runique::prelude::*;

use super::{
    chart_card::{SERIES, day_and_month, relative_delta, written_minutes, written_number},
    filters::Settings,
    overview::Ask,
};
use crate::guild::analytics::period_comparison;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::shared::{
    charts::{Chart, Kind, Plot, Series},
    measures::{Change, MetricTab, PageTab},
    translated_texts::{change_in, text, text_with},
};

const TAB: &str = "weekly";
/// How far back the reference may be.
const FURTHEST: u32 = 5;
/// The measures, as the bot names them, and their names.
const METRICS: [(&str, &str); 6] = [
    ("messages", "anx_metric_messages"),
    ("activeMembers", "anx_alert_m_active"),
    ("voiceMinutes", "anx_metric_voice"),
    ("joins", "anx_live_joins"),
    ("leaves", "anx_growth_left"),
    ("sanctions", "anx_fact_sanctions"),
];
const WEEK_DAYS: [&str; 7] = [
    "anx_day_mon",
    "anx_day_tue",
    "anx_day_wed",
    "anx_day_thu",
    "anx_day_fri",
    "anx_day_sat",
    "anx_day_sun",
];

/// What the address says of the comparison.
#[derive(Deserialize, Default)]
pub struct Asked {
    /// `month`, or the week.
    span: Option<String>,
    /// How many weeks or months back the reference is.
    back: Option<u32>,
    /// `1`: against the whole reference, not to date.
    whole: Option<String>,
    /// `1`: day by day, not added up.
    daily: Option<String>,
}

/// The comparison asked, with the address of each change.
#[derive(Clone, Copy)]
struct Asking {
    is_month: bool,
    back: u32,
    to_date: bool,
    cumulative: bool,
}

impl Asking {
    fn of(asked: &Asked) -> Self {
        Self {
            is_month: asked.span.as_deref() == Some("month"),
            back: asked.back.unwrap_or(1).clamp(1, FURTHEST),
            to_date: asked.whole.as_deref() != Some("1"),
            cumulative: asked.daily.as_deref() != Some("1"),
        }
    }

    /// The link to this view with `changed` made to the comparison.
    fn href(&self, settings: &Settings, metric: &str, changed: Self) -> String {
        let on = |is: bool| (!is).then(|| "1".to_string());
        settings.href(
            TAB,
            &[
                ("metric", Some(metric.to_string())),
                ("span", changed.is_month.then(|| "month".to_string())),
                ("back", (changed.back > 1).then(|| changed.back.to_string())),
                ("whole", on(changed.to_date)),
                ("daily", on(changed.cumulative)),
            ],
        )
    }

    fn with(&self, change: impl FnOnce(&mut Self)) -> Self {
        let mut changed = *self;
        change(&mut changed);
        changed
    }

    fn reference_name(&self, back: u32) -> String {
        let count = back.to_string();
        match (self.is_month, back) {
            (false, 1) => text("anx_pc_last_week"),
            (false, _) => text_with("anx_pc_weeks_ago", &[("n", &count)]),
            (true, 1) => text("anx_pc_last_month"),
            (true, _) => text_with("anx_pc_months_ago", &[("n", &count)]),
        }
    }
}

/// What the bot answers to `/analytics/weekly-comparison`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    ranges: Ranges,
    this_week: Totals,
    last_week: Totals,
    last_week_to_date: Totals,
    active_members: Active,
    daily: Vec<Daily>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Ranges {
    current: CurrentRange,
    previous: PreviousRange,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CurrentRange {
    start: String,
    end: String,
    elapsed_days: i64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PreviousRange {
    start: String,
    end: String,
    to_date_end: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Totals {
    messages: f64,
    voice_minutes: f64,
    joins: f64,
    leaves: f64,
    sanctions: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Active {
    current: f64,
    previous_to_date: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Daily {
    index: usize,
    current: Option<Day>,
    previous: Option<Day>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Day {
    messages: f64,
    voice_minutes: f64,
    joins: f64,
    leaves: f64,
    sanctions: f64,
    active_members: f64,
}

impl Totals {
    fn of(&self, metric: &str) -> f64 {
        match metric {
            "voiceMinutes" => self.voice_minutes,
            "joins" => self.joins,
            "leaves" => self.leaves,
            "sanctions" => self.sanctions,
            _ => self.messages,
        }
    }
}

impl Day {
    fn of(&self, metric: &str) -> f64 {
        match metric {
            "activeMembers" => self.active_members,
            "voiceMinutes" => self.voice_minutes,
            "joins" => self.joins,
            "leaves" => self.leaves,
            "sanctions" => self.sanctions,
            _ => self.messages,
        }
    }
}

/// What `components/analytics/weekly.html` shows.
#[derive(Serialize)]
pub struct Weekly {
    spans: Vec<PageTab>,
    references: Vec<PageTab>,
    to_date: Toggle,
    cumulative: Toggle,
    /// The bot didn't answer.
    failed: bool,
    figures: Vec<MetricTab>,
    headline: String,
    description: String,
    chart: Option<Chart>,
    current_label: String,
    rows: Vec<TableRow>,
}

#[derive(Serialize)]
struct Toggle {
    label: String,
    title: Option<String>,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct TableRow {
    label: String,
    current: String,
    to_date: String,
    whole: String,
    change: String,
}

pub async fn load(ask: &Ask<'_>, asked: &Asked) -> Weekly {
    let settings = ask.settings;
    let asking = Asking::of(asked);
    let metric = METRICS
        .iter()
        .find(|(id, _)| settings.metric.as_deref() == Some(id))
        .unwrap_or(&METRICS[0])
        .0;
    let path = format!(
        "/analytics/weekly-comparison?offset={}&mode={}",
        asking.back,
        if asking.is_month { "month" } else { "week" }
    );
    let answer = read_answer::<Answer>(async {
        period_comparison::read(
            ask.visit.engine(),
            ask.visit.member.clone(),
            query_in(&path)?,
        )
        .await
    })
    .await;
    let href = |changed: Asking| asking.href(settings, metric, changed);
    let spans = [(false, "anx_pc_week"), (true, "anx_pc_month")]
        .into_iter()
        .map(|(is_month, label)| PageTab {
            label: text(label),
            icon: "",
            href: href(asking.with(|asking| {
                asking.is_month = is_month;
                asking.back = 1;
            })),
            active: asking.is_month == is_month,
        })
        .collect();
    let references = (1..=FURTHEST)
        .map(|back| PageTab {
            label: asking.reference_name(back),
            icon: "",
            href: href(asking.with(|asking| asking.back = back)),
            active: asking.back == back,
        })
        .collect();
    let to_date = Toggle {
        label: text("anx_pc_to_date"),
        title: Some(text("anx_pc_to_date_hint")),
        href: href(asking.with(|asking| asking.to_date = !asking.to_date)),
        active: asking.to_date,
    };
    let cumulative = Toggle {
        label: text("anx_pc_cumulative"),
        title: None,
        href: href(asking.with(|asking| asking.cumulative = !asking.cumulative)),
        active: asking.cumulative,
    };
    let current_label = text(if asking.is_month {
        "anx_pc_this_month"
    } else {
        "anx_pc_this_week"
    });
    let Some(answer) = answer else {
        return Weekly {
            spans,
            references,
            to_date,
            cumulative,
            failed: true,
            figures: Vec::new(),
            headline: String::new(),
            description: String::new(),
            chart: None,
            current_label,
            rows: Vec::new(),
        };
    };
    let current = |metric: &str| {
        if metric == "activeMembers" {
            answer.active_members.current
        } else {
            answer.this_week.of(metric)
        }
    };
    let reference = |metric: &str| {
        if metric == "activeMembers" {
            answer.active_members.previous_to_date
        } else if asking.to_date {
            answer.last_week_to_date.of(metric)
        } else {
            answer.last_week.of(metric)
        }
    };
    let written = |metric: &str| -> fn(f64) -> String {
        if metric == "voiceMinutes" {
            written_minutes
        } else {
            written_number
        }
    };
    let change = |metric: &str| match relative_delta(current(metric), reference(metric)) {
        Some(delta) => change_in(delta, "percent", "n"),
        None => text("anx_delta_new"),
    };
    let figures = METRICS
        .iter()
        .enumerate()
        .map(|(at, (id, label))| {
            let mut tab = MetricTab::new(text(label), written(id)(current(id)), &[], SERIES[at]);
            let mut moved = Change::since(current(id), reference(id));
            if matches!(*id, "leaves" | "sanctions") {
                moved = moved.inverted();
            }
            tab.change = Some(moved);
            tab.hint = (*id == "activeMembers").then(|| text("anx_pc_active_hint"));
            tab.href = asking.href(settings, id, asking);
            tab.active = *id == metric;
            tab
        })
        .collect();
    let reference_label = asking.reference_name(asking.back);
    let headline = text_with(
        "anx_pc_headline",
        &[
            ("metric", &text(metric_label(metric)).to_lowercase()),
            ("change", &change(metric)),
            ("reference", &reference_label.to_lowercase()),
            (
                "scope",
                &if asking.to_date {
                    text_with(
                        "anx_pc_scope_to_date",
                        &[("days", &answer.ranges.current.elapsed_days.to_string())],
                    )
                } else {
                    text("anx_pc_scope_full")
                },
            ),
        ],
    );
    let description = if asking.to_date {
        text_with(
            "anx_pc_to_date_desc",
            &[("end", &day_and_month(&answer.ranges.previous.to_date_end))],
        )
    } else {
        text("anx_pc_full_desc")
    };
    let along = |pick: fn(&Daily) -> Option<&Day>| -> Vec<Option<f64>> {
        let values = answer
            .daily
            .iter()
            .map(|day| pick(day).map(|day| day.of(metric)));
        // An added-up head count means nothing: the active members stay by day.
        if !asking.cumulative || metric == "activeMembers" {
            return values.collect();
        }
        let mut sum = 0.0;
        values
            .map(|value| {
                value.map(|value| {
                    sum += value;
                    sum
                })
            })
            .collect()
    };
    let span_of =
        |start: &str, end: &str| format!("({} – {})", day_and_month(start), day_and_month(end));
    let written_now = written(metric);
    let chart = (!answer.daily.is_empty()).then(|| {
        Plot {
            color: SERIES[0],
            names: answer
                .daily
                .iter()
                .map(|day| {
                    if asking.is_month {
                        (day.index + 1).to_string()
                    } else {
                        WEEK_DAYS
                            .get(day.index)
                            .map(|name| text(name))
                            .unwrap_or_default()
                    }
                })
                .collect(),
            series: vec![
                Series {
                    label: format!(
                        "{current_label} {}",
                        span_of(&answer.ranges.current.start, &answer.ranges.current.end)
                    ),
                    kind: Kind::Main,
                    values: along(|day| day.current.as_ref()),
                },
                Series {
                    label: format!(
                        "{reference_label} {}",
                        span_of(&answer.ranges.previous.start, &answer.ranges.previous.end)
                    ),
                    kind: Kind::Previous,
                    values: along(|day| day.previous.as_ref()),
                },
            ],
            range: None,
            has_bars: false,
            written: &written_now,
        }
        .draw()
    });
    let rows = METRICS
        .iter()
        .map(|(id, label)| {
            let shown = written(id);
            TableRow {
                label: text(label),
                current: shown(current(id)),
                to_date: shown(if *id == "activeMembers" {
                    answer.active_members.previous_to_date
                } else {
                    answer.last_week_to_date.of(id)
                }),
                whole: if *id == "activeMembers" {
                    "–".to_string()
                } else {
                    shown(answer.last_week.of(id))
                },
                change: change(id),
            }
        })
        .collect();
    Weekly {
        spans,
        references,
        to_date,
        cumulative,
        failed: false,
        figures,
        headline,
        description,
        chart,
        current_label,
        rows,
    }
}

fn metric_label(metric: &str) -> &'static str {
    METRICS
        .iter()
        .find(|(id, _)| *id == metric)
        .map_or("anx_metric_messages", |(_, label)| label)
}
