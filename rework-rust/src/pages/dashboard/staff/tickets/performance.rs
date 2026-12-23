//! How the support does over a period: its curve, its queue, each member of
//! the staff and what the tickets are about.
use chrono_tz::Tz;
use runique::prelude::*;

use super::PATH;
use crate::guild::tickets;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::shared::{
    charts::{Chart, Kind, Plot, Series},
    measures::{Change, Figure, MetricTab, PageTab},
    member_visit::Visit,
    page_links::link_to,
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{decimal, duration, number, percent, short_day, text, text_with},
};

const PERIODS: [(&str, &str); 3] = [
    ("7", "an_period_7d"),
    ("30", "an_period_30d"),
    ("90", "an_period_90d"),
];
/// A rating under it is a warning.
const LOW_RATING: f64 = 3.5;
/// The shortest bar of a member, out of 100.
const SHORTEST_BAR: f64 = 2.0;

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    days: String,
    /// `no` hides the period before.
    compare: String,
    metric: String,
    sort: String,
}

/// `/tickets/stats`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    window: Window,
    daily: Daily,
    previous: Previous,
    volume: Volume,
    first_response: Delay,
    resolution: Delay,
    sla: Sla,
    satisfaction: Satisfaction,
    backlog: Backlog,
    unanswered: Unanswered,
    agents: Vec<Agent>,
    by_type: Vec<ByType>,
    by_tag: Vec<ByTag>,
}

#[derive(Deserialize)]
struct Window {
    from: String,
    to: String,
}

#[derive(Deserialize)]
struct Daily {
    dates: Vec<String>,
    current: DailySeries,
    previous: DailySeries,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DailySeries {
    created: Vec<f64>,
    closed: Vec<f64>,
    first_response: Vec<Option<f64>>,
    resolution: Vec<Option<f64>>,
    satisfaction: Vec<Option<f64>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Previous {
    created: f64,
    closed: f64,
    first_response_median: Option<f64>,
    resolution_median: Option<f64>,
    satisfaction: Option<f64>,
}

#[derive(Deserialize)]
struct Volume {
    created: f64,
    closed: f64,
}

/// In minutes.
#[derive(Deserialize)]
struct Delay {
    median: Option<f64>,
    p90: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sla {
    configured: bool,
    first_response_met: Option<f64>,
    resolution_met: Option<f64>,
}

#[derive(Deserialize)]
struct Satisfaction {
    average: Option<f64>,
    count: i64,
    distribution: Vec<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Backlog {
    active: i64,
    unassigned: i64,
    waiting_staff: i64,
    breached: i64,
    oldest_active_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct Unanswered {
    tickets: i64,
    reminders: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Agent {
    user_id: String,
    name: String,
    handled: i64,
    closed: i64,
    first_response: Delay,
    resolution: Delay,
    rating: Option<f64>,
    ratings: i64,
    open_now: i64,
    unanswered: i64,
}

#[derive(Deserialize)]
struct ByType {
    label: String,
    count: i64,
    resolution: Delay,
}

#[derive(Deserialize)]
struct ByTag {
    tag: String,
    count: i64,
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
    columns: Vec<Column>,
    agents: Vec<AgentRow>,
    by_type: Vec<Bar>,
    by_tag: Vec<Bar>,
    ratings: Vec<Bar>,
}

#[derive(Serialize)]
struct Todo {
    text: String,
    queue: String,
}

#[derive(Serialize)]
struct Column {
    label: String,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct AgentRow {
    member: ShownMember,
    /// Against the one who handled the most, out of 100.
    bar: f64,
    handled: String,
    closed: String,
    first_response: String,
    resolution: String,
    rating: String,
    ratings: Option<String>,
    is_rating_low: bool,
    open_now: String,
    unanswered: String,
    has_unanswered: bool,
}

/// As `components/analytics/bar_list.html` takes it.
#[derive(Serialize)]
struct Bar {
    label: String,
    sub: Option<String>,
    value_label: String,
    percent: f64,
    color: Option<&'static str>,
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
        tickets::statistics::read(visit.engine(), visit.member.clone(), query_in(&path)?).await
    })
    .await?;
    let links = Links {
        asked: &asked,
        guild_id: visit.guild_id(),
    };
    Some(links.performance(&stats, files))
}

/// `asked` if it is one of the choices, else `usual`.
fn one_of(asked: &str, choices: &[&str], usual: &str) -> String {
    let is_known = choices.contains(&asked);
    if is_known { asked } else { usual }.to_string()
}

impl Asked {
    fn checked(self) -> Self {
        Self {
            days: one_of(&self.days, &PERIODS.map(|(days, _)| days), "30"),
            compare: one_of(&self.compare, &["no"], ""),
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
                .map(|sort| Column {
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

    fn metric(&self, measure: &Measure, stats: &Stats, is_compared: bool) -> MetricTab {
        let (now, before) = (measure.now)(stats);
        let recent: Vec<f64> = (measure.daily)(&stats.daily.current)
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect();
        let change = now
            .zip(before)
            .filter(|_| is_compared)
            .map(|(now, before)| Change::since(now, before))
            .map(|change| {
                if measure.is_delay {
                    change.inverted()
                } else {
                    change
                }
            });
        MetricTab {
            change,
            hint: (measure.hint)(stats),
            href: self.with(|asked| asked.metric = measure.id.to_string()),
            active: measure.id == self.asked.metric,
            ..MetricTab::new(
                text(measure.label),
                (measure.written)(now),
                &recent,
                measure.color,
            )
        }
    }

    fn chart(&self, stats: &Stats, is_compared: bool) -> Chart {
        let shown = Measure::called(&self.asked.metric);
        let current = (shown.daily)(&stats.daily.current);
        let mut series = vec![Series {
            label: text(shown.label),
            kind: Kind::Main,
            values: current.clone(),
        }];
        if is_compared {
            let mut before = (shown.daily)(&stats.daily.previous);
            before.truncate(current.len());
            series.push(Series {
                label: text("th_previous_period"),
                kind: Kind::Previous,
                values: before,
            });
        }
        Plot {
            color: shown.color,
            names: stats.daily.dates.iter().map(|day| short_day(day)).collect(),
            series,
            range: None,
            // Counts read better as bars, delays and ratings as a curve.
            has_bars: !shown.is_delay && shown.id != "satisfaction",
            written: &|value| (shown.written)(Some(value)),
        }
        .draw()
    }

    fn agents(&self, agents: &[Agent], files: &MemberFiles) -> Vec<AgentRow> {
        let sort = Sort::called(&self.asked.sort);
        let mut agents: Vec<&Agent> = agents.iter().collect();
        agents.sort_by(|a, b| (sort.value)(b).total_cmp(&(sort.value)(a)));
        let most = agents.iter().map(|agent| agent.handled).max();
        let most = most.unwrap_or_default().max(1) as f64;
        agents
            .into_iter()
            .map(|agent| AgentRow {
                member: files.show(&agent.user_id, Some(&agent.name), None),
                bar: (agent.handled as f64 / most * 100.0).max(SHORTEST_BAR),
                handled: number(agent.handled),
                closed: number(agent.closed),
                first_response: in_minutes(agent.first_response.median),
                resolution: in_minutes(agent.resolution.median),
                rating: rating(agent.rating),
                ratings: (agent.ratings > 0).then(|| number(agent.ratings)),
                is_rating_low: agent.rating.is_some_and(|rating| rating < LOW_RATING),
                open_now: number(agent.open_now),
                unanswered: number(agent.unanswered),
                has_unanswered: agent.unanswered > 0,
            })
            .collect()
    }
}

/// The queue now, without a curve.
fn live(stats: &Stats) -> Vec<Figure> {
    let (sla, backlog) = (&stats.sla, &stats.backlog);
    let met = |share: Option<f64>| share.map_or_else(|| "—".to_string(), |share| percent(share, 1));
    let count = |label, value: i64| Figure::new(label, number(value));
    vec![
        Figure::new(
            "th_kpi_sla",
            if sla.configured {
                met(sla.first_response_met.or(sla.resolution_met))
            } else {
                "—".to_string()
            },
        )
        .hint(if sla.configured {
            text_with(
                "th_kpi_sla_hint",
                &[
                    ("first", &met(sla.first_response_met)),
                    ("resolution", &met(sla.resolution_met)),
                ],
            )
        } else {
            text("th_kpi_sla_none")
        }),
        count("th_kpi_backlog", backlog.active),
        count("th_view_unassigned", backlog.unassigned),
        count("th_view_waiting", backlog.waiting_staff),
        count("th_view_breached", backlog.breached),
        count("th_kpi_unanswered", stats.unanswered.tickets).hint(text_with(
            "th_kpi_unanswered_hint",
            &[("count", &stats.unanswered.reminders.to_string())],
        )),
        Figure::new(
            "th_kpi_oldest",
            in_minutes(
                backlog
                    .oldest_active_at
                    .map(|oldest| (Utc::now() - oldest).num_seconds() as f64 / 60.0),
            ),
        ),
    ]
}

/// A bar each, against the longest.
fn bars(
    items: impl Iterator<Item = (String, Option<String>, i64)>,
    color: Option<&'static str>,
) -> Vec<Bar> {
    let items: Vec<_> = items.collect();
    let most = items.iter().map(|(.., count)| *count).max();
    let most = most.unwrap_or_default().max(1) as f64;
    items
        .into_iter()
        .map(|(label, sub, count)| Bar {
            label,
            sub,
            value_label: number(count),
            percent: (count as f64 / most * 100.0).max(1.5),
            color,
        })
        .collect()
}

/// A delay in minutes, `—` without one.
fn in_minutes(minutes: Option<f64>) -> String {
    minutes.map_or_else(|| "—".to_string(), |minutes| duration(minutes * 60.0))
}

/// `P90 : 3 h`, when there is one.
fn p90(delay: &Delay) -> Option<String> {
    let p90 = delay.p90?;
    Some(text_with("th_p90", &[("time", &in_minutes(Some(p90)))]))
}

/// `4,3/5`, `—` without one.
fn rating(rating: Option<f64>) -> String {
    rating.map_or_else(
        || "—".to_string(),
        |rating| format!("{}/5", decimal(rating, 1)),
    )
}

/// A figure of the period, and its curve.
struct Measure {
    id: &'static str,
    label: &'static str,
    color: &'static str,
    is_delay: bool,
    daily: fn(&DailySeries) -> Vec<Option<f64>>,
    /// The period, and the one before.
    now: fn(&Stats) -> (Option<f64>, Option<f64>),
    hint: fn(&Stats) -> Option<String>,
    written: fn(Option<f64>) -> String,
}

impl Measure {
    const ALL: [Self; 5] = [
        Self {
            id: "created",
            label: "th_kpi_created",
            color: "var(--series-1)",
            is_delay: false,
            daily: |series| series.created.iter().copied().map(Some).collect(),
            now: |stats| (Some(stats.volume.created), Some(stats.previous.created)),
            hint: |_| None,
            written: |count| number(count.unwrap_or_default().round() as i64),
        },
        Self {
            id: "closed",
            label: "th_legend_closed",
            color: "var(--series-2)",
            is_delay: false,
            daily: |series| series.closed.iter().copied().map(Some).collect(),
            now: |stats| (Some(stats.volume.closed), Some(stats.previous.closed)),
            hint: |_| None,
            written: |count| number(count.unwrap_or_default().round() as i64),
        },
        Self {
            id: "firstResponse",
            label: "th_kpi_first_response",
            color: "var(--series-3)",
            is_delay: true,
            daily: |series| series.first_response.clone(),
            now: |stats| {
                (
                    stats.first_response.median,
                    stats.previous.first_response_median,
                )
            },
            hint: |stats| p90(&stats.first_response),
            written: in_minutes,
        },
        Self {
            id: "resolution",
            label: "th_kpi_resolution",
            color: "var(--series-4)",
            is_delay: true,
            daily: |series| series.resolution.clone(),
            now: |stats| (stats.resolution.median, stats.previous.resolution_median),
            hint: |stats| p90(&stats.resolution),
            written: in_minutes,
        },
        Self {
            id: "satisfaction",
            label: "th_kpi_csat",
            color: "var(--series-5)",
            is_delay: false,
            daily: |series| series.satisfaction.clone(),
            now: |stats| (stats.satisfaction.average, stats.previous.satisfaction),
            hint: |stats| {
                let count = stats.satisfaction.count.to_string();
                Some(text_with("th_kpi_csat_count", &[("count", &count)]))
            },
            written: rating,
        },
    ];

    /// The one called `id`, else the tickets created.
    fn called(id: &str) -> &'static Self {
        const MEASURES: &[Measure] = &Measure::ALL;
        MEASURES
            .iter()
            .find(|measure| measure.id == id)
            .unwrap_or(&MEASURES[0])
    }
}

/// How the staff is ordered, the most first.
struct Sort {
    id: &'static str,
    label: &'static str,
    value: fn(&Agent) -> f64,
}

impl Sort {
    const ALL: [Self; 7] = [
        Self {
            id: "handled",
            label: "th_col_handled",
            value: |agent| agent.handled as f64,
        },
        Self {
            id: "closed",
            label: "th_col_closed",
            value: |agent| agent.closed as f64,
        },
        Self {
            id: "firstResponse",
            label: "th_col_first_response",
            value: |agent| -agent.first_response.median.unwrap_or(f64::INFINITY),
        },
        Self {
            id: "resolution",
            label: "th_col_resolution",
            value: |agent| -agent.resolution.median.unwrap_or(f64::INFINITY),
        },
        Self {
            id: "rating",
            label: "th_col_csat",
            value: |agent| agent.rating.unwrap_or(-1.0),
        },
        Self {
            id: "openNow",
            label: "th_col_open",
            value: |agent| agent.open_now as f64,
        },
        Self {
            id: "unanswered",
            label: "th_col_unanswered",
            value: |agent| agent.unanswered as f64,
        },
    ];

    /// The one called `id`, else by tickets handled.
    fn called(id: &str) -> &'static Self {
        const SORTS: &[Sort] = &Sort::ALL;
        SORTS.iter().find(|sort| sort.id == id).unwrap_or(&SORTS[0])
    }
}
