//! What is left to set up.
use runique::prelude::*;

use super::put_aside::menu_item;
use tools::{
    forms::menu_items::MenuItem,
    page::{
        page_links::link_to,
        setup_steps::{step_guide, step_texts},
    },
    writing::translated_texts::text_with,
};

const FIRST_STEPS: usize = 3;

#[derive(Deserialize)]
pub(super) struct Setup {
    pub(super) done: usize,
    pub(super) total: usize,
    pub(super) missing: Vec<Step>,
}

#[derive(Deserialize)]
pub(super) struct Step {
    pub(super) key: String,
    pub(super) label: String,
    pub(super) href: String,
    detail: Option<String>,
    why: Option<String>,
}

#[derive(Serialize)]
pub(super) struct SetupCard {
    progress: String,
    done: usize,
    total: usize,
    steps: Vec<StepLine>,
    more: Option<String>,
    pub(super) href: String,
    menu: Vec<MenuItem>,
}

#[derive(Serialize)]
struct StepLine {
    key: String,
    title: String,
    why: Option<String>,
    missing: Option<String>,
    /// What to do on its page, shown beside the setting.
    guide: Option<String>,
    href: String,
    menu_id: String,
    menu_label: String,
    menu: Vec<MenuItem>,
}

impl SetupCard {
    pub(super) fn of(setup: Setup, guild_id: &str, sends: &dyn Fn(&str) -> String) -> Self {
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
    pub(super) fn of(step: Step, guild_id: &str, sends: &dyn Fn(&str) -> String) -> Self {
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
            guide: step_guide(&step.key),
            href: link_to(guild_id, &step.href),
            key: step.key,
        }
    }
}
