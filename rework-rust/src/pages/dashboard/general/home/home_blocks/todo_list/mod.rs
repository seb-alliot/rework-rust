//! "To do" on the home page: what waits for the staff, and what is left to set
//! up, without what the member put aside.
mod put_aside;
mod setup_steps;

use runique::prelude::*;

use pages_core::dashboard::shared::{
    forms::menu_items::MenuItem,
    page::page_links::link_to,
    writing::translated_texts::{distance_to, text, text_with},
};
use put_aside::{ONLY_SNOOZED, menu_item};
use setup_steps::{Setup, SetupCard};

pub use put_aside::PutAside;

/// The subjects shown before the list folds.
const FIRST_TASKS: usize = 6;

const PREVIEWS: usize = 2;

/// What `/home-tasks` answers.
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

#[derive(Serialize)]
pub struct Todo {
    pub count: usize,
    first: Vec<TaskLine>,
    others: Vec<TaskLine>,
    show_others: String,
    hidden: Option<String>,
    /// Where the form of the menus is sent to show everything again.
    restores: String,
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
    menu_id: String,
    menu_label: String,
    menu: Vec<MenuItem>,
}

impl Todo {
    pub fn of(home: HomeTasks, aside: &PutAside, guild_id: &str) -> Self {
        let sends = |deed: &str| format!("{}/home/todo/{deed}", link_to(guild_id, "/"));
        let all = home.tasks.len();
        let mut first: Vec<TaskLine> = home
            .tasks
            .iter()
            .filter(|task| !aside.hides(task))
            .map(|task| TaskLine::of(task, guild_id, &sends))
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
                .map(|setup| SetupCard::of(setup, guild_id, &sends)),
            restores: sends("restore"),
        }
    }
}

impl TaskLine {
    fn of(task: &Task, guild_id: &str, sends: &dyn Fn(&str) -> String) -> Self {
        let title = text(&format!("home_task_{}", task.key));
        let address = format!("{}?key={}&count={}", sends("snooze"), task.key, task.count);
        let mut menu = vec![menu_item("home_todo_snooze", "clock", address)];
        if !ONLY_SNOOZED.contains(&task.key.as_str()) {
            let address = format!("{}?key={}", sends("hide"), task.key);
            menu.push(menu_item("home_todo_hide", "eye-off", address));
        }
        // Their previews are dates to come.
        let is_dated = matches!(task.key.as_str(), "meetings_upcoming" | "staff_tasks_mine");
        let (tone, severity) = match task.severity.as_str() {
            "critical" => ("danger", Some("home_todo_sev_critical")),
            "warning" => ("warning", Some("home_todo_sev_warning")),
            _ => ("primary", None),
        };
        Self {
            menu_id: format!("todo-menu-{}", task.key),
            menu_label: text_with("home_todo_menu", &[("title", &title)]),
            menu,
            title,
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
