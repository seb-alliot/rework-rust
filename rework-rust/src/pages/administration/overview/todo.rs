//! What waits for a decision on the home of the console, the worst first.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::answers::{Answers, Billing, Customer, ErrorGroup, Health, Stats};
use tools::writing::translated_texts::{number, text, text_with};

/// Past it, the bot is about to run out of memory.
const FULL_MEMORY: i64 = 85;
/// Past it, a command may expire before its answer, in milliseconds.
pub const SLOW_PING: i64 = 250;
/// A memory that grew this much over the period looks like a leak, in percent.
const LEAKING: f64 = 25.0;
/// An access that ends within it is worth a look.
const ENDS_SOON: TimeDelta = TimeDelta::days(3);
const RECENT: TimeDelta = TimeDelta::hours(24);
const LONGEST_ERROR: usize = 80;
const MOST_NAMES: usize = 3;
/// What Stripe says of a payment that failed.
const UNPAID: [&str; 2] = ["past_due", "unpaid"];

#[derive(Serialize)]
pub struct Todo {
    pub tone: &'static str,
    icon: &'static str,
    title: String,
    detail: String,
    href: &'static str,
}

impl Todo {
    fn danger(icon: &'static str, title: String, detail: String, href: &'static str) -> Self {
        Self {
            tone: "danger",
            icon,
            title,
            detail,
            href,
        }
    }

    fn warning(icon: &'static str, title: String, detail: String, href: &'static str) -> Self {
        Self {
            tone: "warning",
            ..Self::danger(icon, title, detail, href)
        }
    }
}

/// `one` for a single thing, else `many` with its `{n}`.
fn one_or_many(count: usize, one: &str, many: &str) -> String {
    let name = if count == 1 { one } else { many };
    text_with(name, &[("n", &number(count as i64))])
}

pub fn is_memory_full(stats: &Stats) -> bool {
    stats.heap_percent() > Some(FULL_MEMORY)
}

pub fn todos(answers: &Answers) -> Vec<Todo> {
    let mut todos = of_bot(answers.stats.as_ref(), answers.health.as_ref());
    todos.extend(of_errors(&answers.errors));
    if answers.open_reports > 0 {
        todos.push(Todo::warning(
            "globe",
            one_or_many(
                answers.open_reports,
                "cns_todo_report_one",
                "cns_todo_report_many",
            ),
            text("cns_todo_report_desc"),
            "/admin/sites",
        ));
    }
    if let Some(billing) = &answers.billing {
        todos.extend(of_payments(billing));
    }
    todos
}

fn of_bot(stats: Option<&Stats>, health: Option<&Health>) -> Vec<Todo> {
    let mut todos = Vec::new();
    match stats {
        None => todos.push(Todo::danger(
            "alert-triangle",
            text("cns_todo_silent"),
            text("cns_todo_silent_desc"),
            "/admin/config",
        )),
        Some(stats) if stats.shards_off() > 0 || stats.shard_count == 0 => {
            todos.push(Todo::danger(
                "zap",
                if stats.shard_count == 0 {
                    text("cns_todo_no_shard")
                } else {
                    let off = stats.shards_off().max(0) as usize;
                    one_or_many(off, "cns_todo_shard_one", "cns_todo_shard_many")
                },
                text("cns_todo_shard_desc"),
                "/admin/shards",
            ));
        }
        Some(_) => {}
    }
    let growth = health.and_then(memory_growth);
    if let Some(stats) = stats.filter(|stats| is_memory_full(stats)) {
        let percent = number(stats.heap_percent().unwrap_or_default());
        todos.push(Todo::danger(
            "cpu",
            text_with("cns_todo_memory", &[("n", &percent)]),
            text("cns_todo_memory_desc"),
            "/admin/shards",
        ));
    } else if let Some(growth) = growth.filter(|growth| *growth > LEAKING) {
        let percent = number(growth.round() as i64);
        todos.push(Todo::warning(
            "trending-up",
            text_with("cns_todo_leak", &[("n", &percent)]),
            text("cns_todo_leak_desc"),
            "/admin/shards",
        ));
    }
    let ping = stats.and_then(Stats::ping);
    if let Some(ping) = ping.filter(|ping| *ping > SLOW_PING) {
        let ping = number(ping);
        todos.push(Todo::warning(
            "activity",
            text_with("cns_todo_ping", &[("n", &ping)]),
            text("cns_todo_ping_desc"),
            "/admin/shards",
        ));
    }
    todos
}

/// How much more memory the bot uses at the end of the period, in percent.
fn memory_growth(health: &Health) -> Option<f64> {
    let first = health.samples.first()?.heap_used;
    let last = health.samples.last()?.heap_used;
    (health.heap_trend_per_hour > 0.0 && first > 0.0).then(|| (last - first) / first * 100.0)
}

fn of_errors(groups: &[ErrorGroup]) -> Option<Todo> {
    let since = Utc::now() - RECENT;
    let recent: Vec<&ErrorGroup> = groups
        .iter()
        .filter(|group| group.last_at > since)
        .collect();
    let most_frequent = recent.iter().max_by_key(|group| group.count)?;
    let count = recent.iter().map(|group| group.count).sum::<i64>();
    let message: String = most_frequent.message.chars().take(LONGEST_ERROR).collect();
    let name = if count == 1 {
        "cns_todo_error_desc_one"
    } else {
        "cns_todo_error_desc_many"
    };
    Some(Todo::warning(
        "terminal",
        one_or_many(recent.len(), "cns_todo_error_one", "cns_todo_error_many"),
        text_with(name, &[("n", &number(count)), ("message", &message)]),
        "/admin/config",
    ))
}

fn of_payments(billing: &Billing) -> Vec<Todo> {
    let mut todos = Vec::new();
    let unpaid: Vec<&Customer> = billing
        .guilds
        .iter()
        .filter(|server| {
            let status = server.stripe_subscription_status.as_deref();
            status.is_some_and(|status| UNPAID.contains(&status))
        })
        .collect();
    if !unpaid.is_empty() {
        todos.push(Todo::warning(
            "credit-card",
            one_or_many(
                unpaid.len(),
                "cns_todo_payment_one",
                "cns_todo_payment_many",
            ),
            first_names(&unpaid),
            "/admin/billing",
        ));
    }
    let now = Utc::now();
    let ending: Vec<&Customer> = billing
        .guilds
        .iter()
        .filter(|server| {
            let end = server.access_expires_at;
            end.is_some_and(|end| end > now && end - now < ENDS_SOON)
        })
        .collect();
    if !ending.is_empty() {
        todos.push(Todo {
            tone: "info",
            ..Todo::danger(
                "clock",
                one_or_many(ending.len(), "cns_todo_access_one", "cns_todo_access_many"),
                first_names(&ending),
                "/admin/billing",
            )
        });
    }
    todos
}

fn first_names(servers: &[&Customer]) -> String {
    let names: Vec<&str> = servers
        .iter()
        .take(MOST_NAMES)
        .map(|server| server.name.as_deref().unwrap_or(&server.id))
        .collect();
    names.join(", ")
}
