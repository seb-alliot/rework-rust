//! This week, or this month, against one before. By default the comparison is
//! « to date »: Monday to Wednesday against Monday to Wednesday, not to call a
//! drop because the week isn't over. The figures pick the measure of the
//! curve, which lays the two periods day by day, added up to compare the pace.
//! It keeps its own window of time: the period of the page doesn't touch it.
mod asked;
mod bot_answers;
mod comparison;

use runique::prelude::*;

use crate::overview::Ask;
use asked::{Asking, FURTHEST};
use bot_answers::Answer;
use comparison::Comparison;
use guild_analytics::activity::period_comparison;
use pages_core::dashboard::shared::{
    answers::route_answers::{query_in, read_answer},
    figures::{
        charts::Chart,
        measures::{MetricTab, PageTab},
    },
    writing::translated_texts::text,
};

pub use asked::Asked;

const TAB: &str = "weekly";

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
    let comparison = Comparison {
        answer: &answer,
        asking,
        metric,
    };
    Weekly {
        spans,
        references,
        to_date,
        cumulative,
        failed: false,
        figures: comparison.figures(settings),
        headline: comparison.headline(),
        description: comparison.description(),
        chart: comparison.chart(&current_label),
        rows: comparison.rows(),
        current_label,
    }
}

fn metric_label(metric: &str) -> &'static str {
    METRICS
        .iter()
        .find(|(id, _)| *id == metric)
        .map_or("anx_metric_messages", |(_, label)| label)
}
