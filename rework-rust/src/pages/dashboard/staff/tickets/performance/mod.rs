//! How the support does over a period: its curve, its queue, each member of
//! the staff and what the tickets are about.
mod bot_answers;
mod curve;
mod queue_and_subjects;
mod staff_table;

use chrono_tz::Tz;
use runique::prelude::*;

use super::PATH;
use bot_answers::{Delay, Stats};
use curve::Measure;
use dashboard_frame::{people::shown_members::MemberFiles, visit::member_visit::Visit};
use guild_tickets as tickets;
use queue_and_subjects::{Bar, Todo, bars, live};
use staff_table::{AgentRow, Sort};
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::{
        charts::Chart,
        measures::{Figure, MetricTab, PageTab},
    },
    page::{filter_links::FilterLink, page_links::link_to},
    writing::translated_texts::{duration, short_day, text, text_with},
};

const PERIODS: [(&str, &str); 3] = [
    ("7", "an_period_7d"),
    ("30", "an_period_30d"),
    ("90", "an_period_90d"),
];

/// A rating under it is a warning.
const LOW_RATING: f64 = 3.5;

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    days: String,
    /// `no` hides the period before.
    compare: String,
    metric: String,
    sort: String,
}

/// As `components/tickets/performance.html` takes it.
#[derive(Serialize)]
pub struct Performance {
    periods: Vec<PageTab>,
    comparison: PageTab,
    range: String,
    /// What waits for the staff, when something does.
    todo: Option<Todo>,
    metrics: Vec<MetricTab>,
    chart: Chart,
    compared_to: String,
    live: Vec<Figure>,
    columns: Vec<FilterLink>,
    agents: Vec<AgentRow>,
    by_type: Vec<Bar>,
    by_tag: Vec<Bar>,
    ratings: Vec<Bar>,
}

/// `None` when the bot doesn't answer.
pub async fn load(
    visit: &Visit,
    files: &MemberFiles<'_>,
    zone: &Tz,
    asked: Asked,
) -> Option<Performance> {
    let asked = asked.checked();
    let path = format!(
        "/tickets/stats?days={}&tz={}",
        asked.days,
        urlencoding::encode(zone.name())
    );
    let stats = read_answer::<Stats>(async {
        tickets::quality::statistics::read(visit.engine(), visit.member.clone(), query_in(&path)?)
            .await
    })
    .await?;
    let links = Links {
        asked: &asked,
        guild_id: visit.guild_id(),
    };
    Some(links.performance(&stats, files))
}

/// `asked` if it is one of the choices, else `usual`.
fn known_or_usual(asked: &str, choices: &[&str], usual: &str) -> String {
    let is_known = choices.contains(&asked);
    if is_known { asked } else { usual }.to_string()
}

impl Asked {
    fn checked(self) -> Self {
        Self {
            days: known_or_usual(&self.days, &PERIODS.map(|(days, _)| days), "30"),
            compare: known_or_usual(&self.compare, &["no"], ""),
            metric: Measure::called(&self.metric).id.to_string(),
            sort: Sort::called(&self.sort).id.to_string(),
        }
    }
}

struct Links<'a> {
    asked: &'a Asked,
    guild_id: &'a str,
}

impl Links<'_> {
    fn with(&self, change: impl FnOnce(&mut Asked)) -> String {
        let mut asked = self.asked.clone();
        change(&mut asked);
        let kept: Vec<String> = [
            ("days", &asked.days, "30"),
            ("compare", &asked.compare, ""),
            ("metric", &asked.metric, Measure::ALL[0].id),
            ("sort", &asked.sort, Sort::ALL[0].id),
        ]
        .into_iter()
        .filter(|(_, value, usual)| value != usual)
        .map(|(key, value, _)| format!("{key}={}", urlencoding::encode(value)))
        .collect();
        let page = link_to(self.guild_id, &format!("{PATH}/performance"));
        if kept.is_empty() {
            page
        } else {
            format!("{page}?{}", kept.join("&"))
        }
    }

    fn performance(&self, stats: &Stats, files: &MemberFiles) -> Performance {
        let is_compared = self.asked.compare.is_empty();
        let backlog = &stats.backlog;
        Performance {
            periods: PERIODS
                .into_iter()
                .map(|(days, label)| PageTab {
                    label: text(label),
                    icon: "",
                    href: self.with(|asked| asked.days = days.to_string()),
                    active: self.asked.days == days,
                })
                .collect(),
            comparison: PageTab {
                label: text("th_compare_previous"),
                icon: if is_compared {
                    "check-square"
                } else {
                    "square"
                },
                href: self.with(|asked| {
                    asked.compare = if is_compared { "no" } else { "" }.to_string();
                }),
                active: is_compared,
            },
            range: text_with(
                "tkp2_range",
                &[
                    (
                        "from",
                        &short_day(stats.window.from.get(..10).unwrap_or_default()),
                    ),
                    (
                        "to",
                        &short_day(stats.window.to.get(..10).unwrap_or_default()),
                    ),
                ],
            ),
            todo: (backlog.unassigned > 0 || backlog.waiting_staff > 0).then(|| Todo {
                text: text_with(
                    "tkp2_todo_text",
                    &[
                        ("unassigned", &backlog.unassigned.to_string()),
                        ("waiting", &backlog.waiting_staff.to_string()),
                        ("breached", &backlog.breached.to_string()),
                    ],
                ),
                queue: link_to(
                    self.guild_id,
                    &format!(
                        "{PATH}?view={}",
                        if backlog.unassigned > 0 {
                            "unassigned"
                        } else {
                            "waiting_staff"
                        }
                    ),
                ),
            }),
            metrics: Measure::ALL
                .iter()
                .map(|measure| self.metric(measure, stats, is_compared))
                .collect(),
            chart: self.chart(stats, is_compared),
            compared_to: if is_compared {
                text("th_previous_period")
            } else {
                String::new()
            },
            live: live(stats),
            columns: Sort::ALL
                .iter()
                .map(|sort| FilterLink {
                    label: text(sort.label),
                    href: self.with(|asked| asked.sort = sort.id.to_string()),
                    active: self.asked.sort == sort.id,
                })
                .collect(),
            agents: self.agents(&stats.agents, files),
            by_type: bars(
                stats.by_type.iter().map(|each| {
                    let sub = each.resolution.median.map(|minutes| {
                        text_with(
                            "th_type_resolution",
                            &[("time", &in_minutes(Some(minutes)))],
                        )
                    });
                    (each.label.clone(), sub, each.count)
                }),
                None,
            ),
            by_tag: bars(
                stats
                    .by_tag
                    .iter()
                    .map(|each| (format!("#{}", each.tag), None, each.count)),
                Some("var(--series-2)"),
            ),
            ratings: bars(
                (1..=5).rev().map(|score: usize| {
                    let count = stats.satisfaction.distribution.get(score - 1).copied();
                    (format!("{score} ★"), None, count.unwrap_or_default())
                }),
                Some("var(--series-5)"),
            ),
        }
    }
}

/// A delay in minutes, `—` without one.
fn in_minutes(minutes: Option<f64>) -> String {
    minutes.map_or_else(|| "—".to_string(), |minutes| duration(minutes * 60.0))
}

/// `P90 : 3 h`, when there is one.
fn ninetieth_percentile_text(delay: &Delay) -> Option<String> {
    let p90 = delay.p90?;
    Some(text_with("th_p90", &[("time", &in_minutes(Some(p90)))]))
}
