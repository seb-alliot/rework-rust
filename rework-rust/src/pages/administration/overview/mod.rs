//! `/admin`: what waits for a decision, the figures that count, a server to
//! find, and the health of the bot over time.
mod answers;
mod todo;

use runique::prelude::*;

use self::{
    answers::{Announcement, Answers, Billing, Decision, Health, Sample, Server, Stats},
    todo::{SLOW_PING, Todo, is_memory_full, todos},
};
use super::{
    console::Console,
    figures::{NOTHING, Tile, ZONE, ago, discord_image, share},
    visit::Visit,
};
use crate::pages::dashboard::shared::{
    charts::{self, Chart, Layer},
    initial_avatars::initial_of,
    measures::PageTab,
    page_links::query_of,
    translated_texts::{Texts, counted, number, text, text_with, texts},
};

const TEMPLATE: &str = "pages/administration/overview.html";
const PATH: &str = "/admin";
/// How often the page is read again, in seconds.
const REFRESH: u32 = 60;
const DAYS_OF_A_WEEK: i64 = 7;
/// How many servers the search lists.
const MOST_FOUND: usize = 6;
const FREE_PLAN: &str = "FREE";
/// How many colors the plans share.
const SHADES: usize = 5;
const MEGABYTE: f64 = 1024.0 * 1024.0;
/// Over how many minutes the health is drawn, and what it is called.
const WINDOWS: [(&str, &str); 3] = [
    ("60", "cns_window_hour"),
    ("360", "cns_window_six_hours"),
    ("1440", "cns_window_day"),
];
const MEASURES: [(&str, &str); 3] = [
    ("memory", "cns_measure_memory"),
    ("ping", "cns_measure_ping"),
    ("reach", "cns_measure_reach"),
];

const TEXTS: &[&str] = &[
    "adm_err_couldn_t_load_the_servers_try_again",
    "cns_actions_empty",
    "cns_actions_link",
    "cns_actions_title",
    "cns_announce",
    "cns_announcements_empty",
    "cns_announcements_link",
    "cns_announcements_title",
    "cns_finder_all",
    "cns_finder_label",
    "cns_finder_none",
    "cns_finder_placeholder",
    "cns_finder_title",
    "cns_generate_code",
    "cns_health_empty",
    "cns_health_title",
    "cns_measure",
    "cns_offers_empty",
    "cns_offers_label",
    "cns_offers_link",
    "cns_offers_title",
    "cns_period",
    "cns_quiet_desc",
    "cns_quiet_title",
    "cns_refresh",
    "cns_todo_title",
    "adm_err_couldn_t_load_billing_try_again",
];

/// `?window=` and `?metric=`: what the health is drawn of.
#[derive(Deserialize)]
pub struct Asked {
    window: Option<String>,
    metric: Option<String>,
}

/// What `pages/administration/overview.html` shows.
#[derive(Serialize)]
struct Overview {
    todos: Vec<Todo>,
    todo_count: String,
    /// Whether one of them can't wait.
    is_pressing: bool,
    /// Nothing waits, as far as what was read says.
    is_quiet: bool,
    tiles: Vec<Tile>,
    finder: Finder,
    /// `None` when the bot didn't say.
    offers: Option<Vec<Offer>>,
    announcements: Vec<Sent>,
    decisions: Vec<Done>,
    health: HealthCard,
    refresh: u32,
    text: Texts,
}

#[derive(Serialize)]
struct Finder {
    is_unread: bool,
    /// The largest servers.
    rows: Vec<Found>,
    /// Every server, the largest first, for the script that searches them.
    all: Vec<Found>,
}

#[derive(Clone, Serialize)]
struct Found {
    id: String,
    name: String,
    initial: String,
    icon: Option<String>,
    members: String,
}

/// A plan and how many servers have it.
#[derive(Serialize)]
struct Offer {
    name: String,
    count: String,
    percent: String,
    width: f64,
    /// The number of its color.
    shade: usize,
}

#[derive(Serialize)]
struct Sent {
    title: String,
    color: String,
    about: String,
    reached: String,
    /// `None` when every server got it.
    failed: Option<String>,
    targeted: String,
}

#[derive(Serialize)]
struct Done {
    summary: String,
    has_succeeded: bool,
    age: String,
}

#[derive(Serialize)]
struct HealthCard {
    description: String,
    measures: Vec<PageTab>,
    windows: Vec<PageTab>,
    /// When each value was taken, in milliseconds: the script writes them at the
    /// hour of the browser.
    instants: Vec<i64>,
    /// One for each measure.
    panels: Vec<Panel>,
}

#[derive(Serialize)]
struct Panel {
    name: &'static str,
    is_shown: bool,
    chart: Option<Chart>,
}

pub async fn overview(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let window = known(&WINDOWS, asked.window.as_deref());
    let metric = known(&MEASURES, asked.metric.as_deref());
    let answers = Answers::read(&visit, window).await;
    let console = Console::of(&visit.session, PATH);
    let page = Overview::of(answers, window, metric);
    visit.show(TEMPLATE, &console, "overview", &page).await
}

/// `asked` if it is one of `choices`, else the first one.
fn known(choices: &[(&'static str, &str)], asked: Option<&str>) -> &'static str {
    choices
        .iter()
        .find(|(value, _)| Some(*value) == asked)
        .map_or(choices[0].0, |(value, _)| *value)
}

impl Overview {
    fn of(answers: Answers, window: &'static str, metric: &'static str) -> Self {
        let todos = todos(&answers);
        Self {
            todo_count: number(todos.len() as i64),
            is_pressing: todos.iter().any(|todo| todo.tone == "danger"),
            is_quiet: todos.is_empty(),
            todos,
            tiles: tiles(&answers),
            finder: Finder::of(answers.servers),
            offers: answers.billing.map(offers),
            announcements: answers.announcements.into_iter().map(Sent::of).collect(),
            decisions: answers.decisions.into_iter().map(Done::of).collect(),
            health: HealthCard::of(
                answers.stats.as_ref(),
                answers.health.as_ref(),
                window,
                metric,
            ),
            refresh: REFRESH,
            text: texts(TEXTS),
        }
    }
}

fn tiles(answers: &Answers) -> Vec<Tile> {
    let stats = answers.stats.as_ref();
    let billing = answers.billing.as_ref();
    let samples = answers
        .health
        .as_ref()
        .map_or(&[] as &[Sample], |health| health.samples.as_slice());
    let recent =
        |of: fn(&Sample) -> f64| charts::spark(&samples.iter().map(of).collect::<Vec<_>>());
    let or_nothing = |value: Option<String>| value.unwrap_or_else(|| NOTHING.to_string());

    let since = Utc::now() - chrono::TimeDelta::days(DAYS_OF_A_WEEK);
    let new = answers
        .servers
        .iter()
        .flatten()
        .filter(|server| server.joined_at.is_some_and(|joined| joined > since))
        .count();
    let new_hint = if new > 0 {
        text_with("cns_tile_servers_hint", &[("n", &number(new as i64))])
    } else {
        String::new()
    };
    let average = stats
        .filter(|stats| stats.guild_count > 0)
        .map(|stats| (stats.user_count as f64 / stats.guild_count as f64).round() as i64);
    let health_tone = match stats {
        Some(stats) if stats.shards_off() != 0 || stats.shard_count == 0 => "danger",
        Some(stats) if is_memory_full(stats) => "danger",
        Some(stats) if stats.average_shard_ping > SLOW_PING => "warning",
        _ => "success",
    };
    vec![
        Tile {
            label: text("cns_space_servers"),
            value: or_nothing(stats.map(|stats| number(stats.guild_count))),
            hint: new_hint,
            icon: "server",
            tone: "info",
            spark: recent(|sample| sample.guilds),
            href: "/admin/servers",
        },
        Tile {
            label: text("cns_tile_members"),
            value: or_nothing(stats.map(|stats| number(stats.user_count))),
            hint: average
                .map(|count| text_with("cns_tile_members_hint", &[("n", &number(count))]))
                .unwrap_or_default(),
            icon: "users",
            tone: "primary",
            spark: None,
            href: "",
        },
        Tile {
            label: text("cns_tile_paying"),
            value: or_nothing(billing.map(|billing| number(paying(billing)))),
            hint: billing
                .map(|billing| {
                    let subscriptions = counted(
                        billing.subscriptions,
                        "cns_subscription_one",
                        "cns_subscription_many",
                    );
                    let trials = counted(billing.trials, "cns_trial_one", "cns_trial_many");
                    format!("{subscriptions} · {trials}")
                })
                .unwrap_or_default(),
            icon: "credit-card",
            tone: "success",
            spark: None,
            href: "/admin/billing",
        },
        Tile {
            label: text("cns_tile_health"),
            value: or_nothing(stats.map(|stats| {
                text_with(
                    "cns_milliseconds",
                    &[("n", &number(stats.average_shard_ping))],
                )
            })),
            hint: stats.map(health_hint).unwrap_or_default(),
            icon: "activity",
            tone: health_tone,
            spark: recent(|sample| sample.average_ping),
            href: "/admin/shards",
        },
    ]
}

fn health_hint(stats: &Stats) -> String {
    text_with(
        "cns_tile_health_hint",
        &[
            ("online", &number(stats.online_shard_count)),
            ("count", &number(stats.shard_count)),
            ("memory", &number(stats.memory_percent())),
        ],
    )
}

/// How many servers have a plan that isn't free.
fn paying(billing: &Billing) -> i64 {
    let paid = billing.counts.iter().filter(|(plan, _)| *plan != FREE_PLAN);
    paid.map(|(_, count)| count).sum()
}

impl Finder {
    fn of(servers: Option<Vec<Server>>) -> Self {
        let is_unread = servers.is_none();
        let mut servers = servers.unwrap_or_default();
        servers.sort_by_key(|server| std::cmp::Reverse(server.member_count));
        let all: Vec<Found> = servers.into_iter().map(Found::of).collect();
        Self {
            is_unread,
            rows: all.iter().take(MOST_FOUND).cloned().collect(),
            all,
        }
    }
}

impl Found {
    fn of(server: Server) -> Self {
        Self {
            initial: initial_of(&server.name),
            icon: discord_image(server.icon.as_deref()),
            members: number(server.member_count),
            id: server.id,
            name: server.name,
        }
    }
}

/// The plans someone has, in the order of the bot.
fn offers(billing: Billing) -> Vec<Offer> {
    let total = billing.counts.values().sum::<i64>() as f64;
    let Billing { plans, counts, .. } = billing;
    plans
        .into_iter()
        .enumerate()
        .filter_map(|(at, plan)| {
            let count = counts.get(&plan.key).copied().filter(|count| *count > 0)?;
            Some(Offer {
                name: plan.name,
                count: number(count),
                percent: share(count as f64, total, 0),
                width: count as f64 / total * 100.0,
                shade: at % SHADES,
            })
        })
        .collect()
}

impl Sent {
    fn of(sent: Announcement) -> Self {
        let by = sent.username.unwrap_or(sent.sent_by);
        Self {
            title: sent.title,
            color: sent.color,
            about: format!("{} · {by}", ago(Some(&sent.created_at))),
            reached: number(sent.success_count),
            failed: (sent.fail_count > 0).then(|| number(sent.fail_count)),
            targeted: text_with(
                "cns_announcement_targeted",
                &[("n", &number(sent.total_targeted))],
            ),
        }
    }
}

impl Done {
    fn of(decision: Decision) -> Self {
        Self {
            has_succeeded: decision.outcome == "OK",
            age: ago(Some(&decision.created_at)),
            summary: decision.summary,
        }
    }
}

impl HealthCard {
    fn of(
        stats: Option<&Stats>,
        health: Option<&Health>,
        window: &'static str,
        metric: &'static str,
    ) -> Self {
        let tab = |label: &str, window: &str, metric: &str, active: bool| PageTab {
            label: text(label),
            icon: "",
            href: format!(
                "{PATH}{}",
                query_of(&[("window", window), ("metric", metric)])
            ),
            active,
        };
        let samples = health
            .map(|health| health.samples.as_slice())
            // A single value draws nothing.
            .filter(|samples| samples.len() > 1);
        Self {
            description: stats
                .map(|stats| text_with("cns_uptime", &[("time", &uptime(stats.uptime))]))
                .unwrap_or_default(),
            measures: MEASURES
                .iter()
                .map(|(name, label)| tab(label, window, name, *name == metric))
                .collect(),
            windows: WINDOWS
                .iter()
                .map(|(name, label)| tab(label, name, metric, *name == window))
                .collect(),
            instants: samples
                .unwrap_or_default()
                .iter()
                .map(|sample| sample.t)
                .collect(),
            panels: MEASURES
                .iter()
                .map(|(name, _)| Panel {
                    name,
                    is_shown: *name == metric,
                    chart: samples.map(|samples| curves(name, samples)),
                })
                .collect(),
        }
    }
}

fn curves(metric: &str, samples: &[Sample]) -> Chart {
    let layer = |label: &str, color: &'static str, of: fn(&Sample) -> f64| Layer {
        label: text(label),
        color,
        values: samples.iter().map(of).collect(),
    };
    let names = samples.iter().map(|sample| hour(sample.t)).collect();
    let whole = |value: f64| number(value.round() as i64);
    match metric {
        "memory" => charts::lines(
            names,
            vec![
                layer("cns_curve_heap", "var(--primary-color)", |sample| {
                    sample.heap_used / MEGABYTE
                }),
                layer("cns_curve_rss", "#a855f7", |sample| sample.rss / MEGABYTE),
            ],
            &|value| text_with("cns_megabytes", &[("n", &whole(value))]),
        ),
        "ping" => charts::lines(
            names,
            vec![
                layer("cns_curve_ping", "#0ea5e9", |sample| sample.average_ping),
                layer("cns_curve_cpu", "#f59e0b", |sample| sample.cpu),
            ],
            &whole,
        ),
        _ => charts::lines(
            names,
            vec![
                layer("cns_space_servers", "#10b981", |sample| sample.guilds),
                layer("cns_curve_shards", "#ef4444", |sample| sample.online_shards),
            ],
            &whole,
        ),
    }
}

/// `18:30`.
fn hour(milliseconds: i64) -> String {
    DateTime::from_timestamp_millis(milliseconds)
        .map(|date| date.with_timezone(&ZONE).format("%H:%M").to_string())
        .unwrap_or_default()
}

/// `3 j 4 h`, `4 h 12 min` or `12 min`.
pub(super) fn uptime(seconds: i64) -> String {
    let (days, hours, minutes) = (
        seconds / 86_400,
        seconds % 86_400 / 3600,
        seconds % 3600 / 60,
    );
    let written = |name: &str, value: i64| text_with(name, &[("n", &number(value))]);
    if days > 0 {
        format!(
            "{} {}",
            written("age_days", days),
            written("age_hours", hours)
        )
    } else if hours > 0 {
        format!(
            "{} {}",
            written("age_hours", hours),
            written("age_minutes", minutes)
        )
    } else {
        written("age_minutes", minutes)
    }
}
