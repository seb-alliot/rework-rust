//! "To do" on the home page: what waits for the staff, and what is left to set
//! up, without what the member put aside. The bot counts them.
use chrono::TimeDelta;
use runique::prelude::*;

use crate::pages::dashboard::shared::{
    page_links::link_to,
    setup_steps::step_texts,
    translated_texts::{distance_to, text, text_with},
};

/// The subjects shown before the list folds.
const FIRST_TASKS: usize = 6;
const FIRST_STEPS: usize = 3;
const PREVIEWS: usize = 2;
/// A snoozed subject comes back after three days.
const LONGEST_SNOOZE_DAYS: i64 = 3;

/// `/home-tasks`, as the bot answers it.
#[derive(Deserialize)]
pub struct HomeTasks {
    tasks: Vec<Task>,
    /// For who may set the server up.
    setup: Option<Setup>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Task {
    key: String,
    severity: String,
    count: i64,
    oldest_at: Option<DateTime<Utc>>,
    href: String,
    #[serde(default)]
    preview: Vec<Preview>,
}

#[derive(Deserialize)]
struct Preview {
    label: String,
    at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct Setup {
    done: usize,
    total: usize,
    missing: Vec<Step>,
}

#[derive(Deserialize)]
struct Step {
    key: String,
    label: String,
    href: String,
    detail: Option<String>,
    why: Option<String>,
}

/// What the member put aside (`preferences::home_todo`).
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PutAside {
    hidden_tasks: Vec<String>,
    snoozed_tasks: HashMap<String, Snooze>,
    hidden_setup: Vec<String>,
    setup_hidden: bool,
}

#[derive(Deserialize)]
struct Snooze {
    count: i64,
    at: DateTime<Utc>,
}

impl PutAside {
    /// A snoozed subject comes back when it grows, or in time.
    fn hides(&self, task: &Task) -> bool {
        self.hidden_tasks.contains(&task.key)
            || self.snoozed_tasks.get(&task.key).is_some_and(|snooze| {
                task.count <= snooze.count
                    && Utc::now() - snooze.at < TimeDelta::days(LONGEST_SNOOZE_DAYS)
            })
    }
}

#[derive(Serialize)]
pub struct Todo {
    pub count: usize,
    first: Vec<TaskLine>,
    others: Vec<TaskLine>,
    show_others: String,
    hidden: Option<String>,
    setup: Option<SetupCard>,
}

#[derive(Serialize)]
struct TaskLine {
    title: String,
    icon: &'static str,
    /// As a `badge`.
    tone: &'static str,
    /// Said when it is more than information.
    severity: Option<String>,
    count: i64,
    href: String,
    previews: Vec<String>,
    since: Option<String>,
}

#[derive(Serialize)]
struct SetupCard {
    progress: String,
    done: usize,
    total: usize,
    steps: Vec<StepLine>,
    more: Option<String>,
    href: String,
}

#[derive(Serialize)]
struct StepLine {
    title: String,
    why: Option<String>,
    missing: Option<String>,
    href: String,
}

impl Todo {
    pub fn of(home: HomeTasks, aside: &PutAside, guild_id: &str) -> Self {
        let all = home.tasks.len();
        let mut first: Vec<TaskLine> = home
            .tasks
            .iter()
            .filter(|task| !aside.hides(task))
            .map(|task| TaskLine::of(task, guild_id))
            .collect();
        let count = first.len();
        let others = first.split_off(count.min(FIRST_TASKS));

        let steps = home.setup.as_ref().map_or(0, |setup| setup.missing.len());
        let setup = home
            .setup
            .filter(|_| !aside.setup_hidden)
            .map(|setup| Setup {
                missing: setup
                    .missing
                    .into_iter()
                    .filter(|step| !aside.hidden_setup.contains(&step.key))
                    .collect(),
                ..setup
            });
        let left = setup.as_ref().map_or(0, |setup| setup.missing.len());
        let hidden = all - count + steps - left;
        Self {
            count,
            first,
            show_others: text_with("home_todo_show_more", &[("n", &others.len().to_string())]),
            others,
            hidden: (hidden > 0)
                .then(|| text_with("home_todo_hidden_count", &[("n", &hidden.to_string())])),
            setup: setup
                .filter(|setup| !setup.missing.is_empty())
                .map(|setup| SetupCard::of(setup, guild_id)),
        }
    }
}

impl TaskLine {
    fn of(task: &Task, guild_id: &str) -> Self {
        // Their previews are dates to come.
        let is_dated = matches!(task.key.as_str(), "meetings_upcoming" | "staff_tasks_mine");
        let (tone, severity) = match task.severity.as_str() {
            "critical" => ("danger", Some("home_todo_sev_critical")),
            "warning" => ("warning", Some("home_todo_sev_warning")),
            _ => ("primary", None),
        };
        Self {
            title: text(&format!("home_task_{}", task.key)),
            icon: icon_of(&task.key),
            tone,
            severity: severity.map(text),
            count: task.count,
            href: link_to(guild_id, &task.href),
            previews: task
                .preview
                .iter()
                .take(PREVIEWS)
                .map(|preview| match &preview.at {
                    Some(at) if is_dated => {
                        let when = if *at > Utc::now() {
                            "date_in"
                        } else {
                            "date_ago"
                        };
                        let when = text_with(when, &[("age", &distance_to(at))]);
                        format!("{} · {when}", preview.label)
                    }
                    _ => preview.label.clone(),
                })
                .collect(),
            since: task
                .oldest_at
                .as_ref()
                .map(|at| text_with("home_todo_oldest", &[("age", &distance_to(at))])),
        }
    }
}

impl SetupCard {
    fn of(setup: Setup, guild_id: &str) -> Self {
        let Setup {
            done,
            total,
            missing,
        } = setup;
        let others = missing.len().saturating_sub(FIRST_STEPS);
        Self {
            progress: text_with(
                "home_setup_progress",
                &[("done", &done.to_string()), ("total", &total.to_string())],
            ),
            done,
            total,
            more: (others > 0)
                .then(|| text_with("home_setup_more_steps", &[("n", &others.to_string())])),
            steps: missing
                .into_iter()
                .take(FIRST_STEPS)
                .map(|step| StepLine::of(step, guild_id))
                .collect(),
            href: link_to(guild_id, "/setup"),
        }
    }
}

impl StepLine {
    fn of(step: Step, guild_id: &str) -> Self {
        let (title, why) = step_texts(&step.key, step.label, step.why);
        Self {
            title,
            why,
            missing: step
                .detail
                .map(|detail| text_with("home_setup_missing_detail", &[("detail", &detail)])),
            href: link_to(guild_id, &step.href),
        }
    }
}

fn icon_of(task: &str) -> &'static str {
    match task {
        "bot_permissions" => "lock",
        "broken_references" => "hash",
        "tickets_pending_validation" | "tickets_unclaimed" => "message-square",
        "ban_appeals_pending" => "gavel",
        "sanction_reports_missing" => "file-text",
        "admin_requests_pending" => "shield",
        "alt_detections" => "user-check",
        "alt_links_pending" => "link",
        "absences_pending" => "calendar",
        "staff_tasks_mine" => "check-circle",
        "polls_unvoted" => "bar-chart",
        "meetings_upcoming" => "users",
        "recruitment_pending" => "user-plus",
        "suggestions_pending" => "thumbs-up",
        "channel_health_alerts" => "activity",
        _ => "git-branch",
    }
}
