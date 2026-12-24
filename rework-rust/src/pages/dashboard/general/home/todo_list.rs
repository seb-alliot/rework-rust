//! "To do" on the home page: what waits for the staff, and what is left to set
//! up, without what the member put aside.
use chrono::{SubsecRound, TimeDelta};
use runique::prelude::*;

use super::writes::TODO_FORM;
use crate::pages::dashboard::shared::{
    menu_items::MenuItem,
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
/// Those that can only be snoozed.
const ONLY_SNOOZED: [&str; 2] = ["bot_permissions", "broken_references"];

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
#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PutAside {
    hidden_tasks: Vec<String>,
    snoozed_tasks: HashMap<String, Snooze>,
    hidden_setup: Vec<String>,
    setup_hidden: bool,
}

#[derive(Serialize, Deserialize)]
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

    /// Forgets the snoozes that hide nothing any more: a subject emptied, then back
    /// with fewer things, would stay hidden. Whether there was any.
    pub fn prune(&mut self, home: &HomeTasks) -> bool {
        let before = self.snoozed_tasks.len();
        self.snoozed_tasks.retain(|key, snooze| {
            let task = home.tasks.iter().find(|task| task.key == *key);
            task.is_some_and(|task| task.count <= snooze.count)
                && Utc::now() - snooze.at < TimeDelta::days(LONGEST_SNOOZE_DAYS)
        });
        self.snoozed_tasks.len() < before
    }

    /// What a menu of the list does to the subject or the step `key`, which held
    /// `count` things. `false` for a deed that doesn't exist.
    pub fn change(&mut self, deed: &str, key: &str, count: i64) -> bool {
        let add = |list: &mut Vec<String>| {
            if list.iter().all(|kept| kept != key) {
                list.push(key.to_string());
            }
        };
        match deed {
            "snooze" => {
                let at = Utc::now().trunc_subsecs(3);
                self.snoozed_tasks
                    .insert(key.to_string(), Snooze { count, at });
            }
            "hide" => {
                add(&mut self.hidden_tasks);
                self.snoozed_tasks.remove(key);
            }
            "skip-step" => add(&mut self.hidden_setup),
            "hide-setup" => self.setup_hidden = true,
            "restore" => *self = Self::default(),
            _ => return false,
        }
        true
    }
}

/// An item of the menus of the list. `name`: that of its text.
fn menu_item(name: &str, icon: &'static str, sends: String) -> MenuItem {
    MenuItem {
        label: text(name),
        description: text(&format!("{name}_desc")),
        icon,
        sends,
        form: TODO_FORM,
        undo: text("home_todo_hidden_toast"),
        ..MenuItem::default()
    }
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

#[derive(Serialize)]
struct SetupCard {
    progress: String,
    done: usize,
    total: usize,
    steps: Vec<StepLine>,
    more: Option<String>,
    href: String,
    menu: Vec<MenuItem>,
}

#[derive(Serialize)]
struct StepLine {
    title: String,
    why: Option<String>,
    missing: Option<String>,
    href: String,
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

impl SetupCard {
    fn of(setup: Setup, guild_id: &str, sends: &dyn Fn(&str) -> String) -> Self {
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
                .map(|step| StepLine::of(step, guild_id, sends))
                .collect(),
            href: link_to(guild_id, "/setup"),
            menu: vec![menu_item(
                "home_setup_hide_block",
                "eye-off",
                sends("hide-setup"),
            )],
        }
    }
}

impl StepLine {
    fn of(step: Step, guild_id: &str, sends: &dyn Fn(&str) -> String) -> Self {
        let address = format!("{}?key={}", sends("skip-step"), step.key);
        let (title, why) = step_texts(&step.key, step.label, step.why);
        Self {
            menu_id: format!("step-menu-{}", step.key),
            menu_label: text_with("home_todo_menu", &[("title", &title)]),
            menu: vec![menu_item("home_setup_skip", "eye-off", address)],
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
