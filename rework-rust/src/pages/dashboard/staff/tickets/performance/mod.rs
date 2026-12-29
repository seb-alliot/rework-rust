//! How the support does over a period: its curve, its queue, each member of
//! the staff and what the tickets are about.
mod bot_answers;
mod curve;
mod queue_and_subjects;
mod staff_table;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::PATH;
pub use bot_answers::Stats;
use bot_answers::{Backlog, Delay};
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
    page::{
        filter_links::FilterLink,
        page_links::{link_to, query_of},
    },
    writing::translated_texts::{duration, short_day, text, text_with},
};

const PERIODS: [(&str, &str); 3] = [
    ("7", "an_period_7d"),
    ("30", "an_period_30d"),
    ("90", "an_period_90d"),
];

/// A rating under it is a warning.
const LOW_RATING: f64 = 3.5;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    days: String,
    /// `no` hides the period before.
    compare: String,
    metric: String,
    sort: String,
}

/// The same, each one of the choices of the page.
#[derive(Clone, Copy)]
pub struct Shown {
    days: &'static str,
    compare: &'static str,
    metric: &'static str,
    sort: &'static str,
}

/// As `components/tickets/performance.html` takes it.
#[derive(Serialize)]
pub struct Performance<'a> {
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
    by_type: Vec<Bar<'a>>,
    by_tag: Vec<Bar<'a>>,
    ratings: Vec<Bar<'a>>,
}

/// `None` when the bot doesn't answer.
pub async fn read(visit: &Visit, asked: Shown, zone: &Tz) -> Option<Stats> {
    let zone = runique::urlencoding::encode(zone.name());
    let path = format!("/tickets/stats?days={}&tz={zone}", asked.days);
    read_answer(async {
        tickets::quality::statistics::read(visit.engine(), visit.member.clone(), query_in(&path)?)
            .await
    })
    .await
}

pub fn shown<'a>(
    guild_id: &str,
    asked: Shown,
    stats: &'a Stats,
    files: &MemberFiles,
) -> Performance<'a> {
    Links { asked, guild_id }.performance(stats, files)
}

impl Shown {
    pub fn of(asked: &Asked) -> Self {
        let mut periods = PERIODS.into_iter().map(|(days, _)| days);
        Self {
            days: periods.find(|days| *days == asked.days).unwrap_or("30"),
            compare: if asked.compare == "no" { "no" } else { "" },
            metric: Measure::called(&asked.metric).id,
            sort: Sort::called(&asked.sort).id,
        }
    }
}

struct Links<'a> {
    asked: Shown,
    guild_id: &'a str,
}

impl Links<'_> {
    fn with(&self, change: impl FnOnce(&mut Shown)) -> String {
        let mut asked = self.asked;
        change(&mut asked);
        let kept = [
            ("days", asked.days, "30"),
            ("compare", asked.compare, ""),
            ("metric", asked.metric, Measure::ALL[0].id),
            ("sort", asked.sort, Sort::ALL[0].id),
        ];
        let kept = kept.map(|(key, value, usual)| (key, if value == usual { "" } else { value }));
        let page = link_to(self.guild_id, &format!("{PATH}/performance"));
        format!("{page}{}", query_of(&kept))
    }

    fn comparison(&self) -> PageTab {
        let is_compared = self.asked.compare.is_empty();
        PageTab {
            label: text("th_compare_previous"),
            icon: if is_compared {
                "check-square"
            } else {
                "square"
            },
            href: self.with(|asked| asked.compare = if is_compared { "no" } else { "" }),
            active: is_compared,
        }
    }

    /// What waits for the staff, when something does.
    fn todo(&self, backlog: &Backlog) -> Option<Todo> {
        let view = if backlog.unassigned > 0 {
            "unassigned"
        } else if backlog.waiting_staff > 0 {
            "waiting_staff"
        } else {
            return None;
        };
        Some(Todo {
            text: text_with(
                "tkp2_todo_text",
                &[
                    ("unassigned", &backlog.unassigned.to_string()),
                    ("waiting", &backlog.waiting_staff.to_string()),
                    ("breached", &backlog.breached.to_string()),
                ],
            ),
            queue: link_to(self.guild_id, &format!("{PATH}?view={view}")),
        })
    }

    fn performance<'s>(&self, stats: &'s Stats, files: &MemberFiles) -> Performance<'s> {
        let is_compared = self.asked.compare.is_empty();
        Performance {
            periods: PERIODS
                .into_iter()
                .map(|(days, label)| PageTab {
                    label: text(label),
                    icon: "",
                    href: self.with(|asked| asked.days = days),
                    active: self.asked.days == days,
                })
                .collect(),
            comparison: self.comparison(),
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
            todo: self.todo(&stats.backlog),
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
                    href: self.with(|asked| asked.sort = sort.id),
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
                    (each.label.as_str().into(), sub, each.count)
                }),
                None,
            ),
            by_tag: bars(
                stats
                    .by_tag
                    .iter()
                    .map(|each| (format!("#{}", each.tag).into(), None, each.count)),
                Some("var(--series-2)"),
            ),
            ratings: bars(
                (1..=5).rev().map(|score: usize| {
                    let count = stats.satisfaction.distribution.get(score - 1).copied();
                    (format!("{score} ★").into(), None, count.unwrap_or_default())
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
