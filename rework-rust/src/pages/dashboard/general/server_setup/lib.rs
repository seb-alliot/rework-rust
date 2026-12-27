//! `/dashboard/{guild_id}/setup`: what is left to set, and where to start.
//! `?part=structure` answers the panel that lays the server out alone.
mod routes;
mod structure;
mod texts;
pub mod writes;

pub use routes::routes;
use runique::{
    axum::{extract::rejection::QueryRejection, response::Redirect},
    prelude::*,
};

use base_web::response::Failure;
use dashboard_frame::{layout::page_frame, visit::member_visit::Visit};
use guild_setup::{Progress, Step};
use tools::{
    page::{
        page_links::link_to,
        setup_steps::{step_guide, step_texts},
    },
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const TEMPLATE: &str = "pages/dashboard/general/server_setup.html";
const PATH: &str = "/setup";
const NEXT_STEPS: usize = 3;

/// The groups in the advised order: their key, text and icon.
const GROUPS: [(&str, &str, &str); 3] = [
    ("essentiel", "setup_group_essential", "star"),
    ("moderation", "setup_group_moderation", "shield"),
    ("engagement", "setup_group_engagement", "users"),
];

/// The pages that set a whole module at once: the address, the page of the menu
/// whose rights they follow, their icon and text.
const PRESETS: [(&str, &str, &str, &str); 5] = [
    (
        "/security/quick-setup",
        "/security",
        "shield",
        "qsh_security",
    ),
    ("/economy-setup", "/economy", "coins", "qsh_economy"),
    ("/leveling", "/leveling", "trophy", "qsh_levels"),
    ("/prestige", "/prestige", "crown", "qsh_prestige"),
    (
        "/channel-health",
        "/channel-health",
        "activity",
        "qsh_channel_health",
    ),
];

/// What `pages/dashboard/general/server_setup.html` shows.
#[derive(Serialize)]
struct SetupPage {
    done: usize,
    total: usize,
    progress: String,
    next: Vec<StepLine>,
    groups: Vec<Group>,
    presets: Vec<Preset>,
    /// Where the panel sends what it changes.
    here: String,
    /// The page of the plans.
    plans: String,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Group {
    title: String,
    description: String,
    icon: &'static str,
    count: String,
    is_done: bool,
    steps: Vec<StepLine>,
}

#[derive(Clone, Serialize)]
struct StepLine {
    key: &'static str,
    title: String,
    why: Option<String>,
    /// What is missing, or the value of a step already done.
    detail: Option<String>,
    is_done: bool,
    /// What to do on its page, shown beside the setting; `None` once it is done.
    guide: Option<String>,
    href: String,
}

#[derive(Serialize)]
struct Preset {
    title: String,
    description: String,
    icon: &'static str,
    href: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    part: Option<String>,
}

pub async fn setup(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let id = visit.guild_id();
    if !visit.member.access.can_manage_settings() {
        return Ok(Redirect::to(&link_to(id, "/")).into_response());
    }
    let Query(asked) = asked.unwrap_or_default();
    if asked.part.as_deref() == Some("structure") {
        return structure::show_structure(&engine, visit).await;
    }
    let progress = async { Progress::read(&engine.db, id).await.map_err(Failure::from) };
    let (shell, progress) =
        tokio::try_join!(page_frame::load(&engine, &visit.member, PATH), progress)?;
    let (Some((shell, _)), Some(progress)) = (shell, progress) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };

    let steps = progress.steps();
    let (total, done) = (steps.len(), steps.iter().filter(|step| step.done).count());
    let lines: Vec<(&str, StepLine)> = steps
        .into_iter()
        .map(|step| (step.group, StepLine::of(step, id)))
        .collect();
    let page = SetupPage {
        done,
        total,
        progress: text_with(
            "setup_progress_count",
            &[("done", &done.to_string()), ("total", &total.to_string())],
        ),
        next: lines
            .iter()
            .filter(|(_, line)| !line.is_done)
            .take(NEXT_STEPS)
            .map(|(_, line)| line.clone())
            .collect(),
        groups: GROUPS
            .into_iter()
            .map(|(key, name, icon)| {
                let steps = lines.iter().filter(|(group, _)| *group == key);
                Group::of(name, icon, steps.map(|(_, line)| line.clone()).collect())
            })
            .collect(),
        presets: PRESETS
            .into_iter()
            .filter(|(_, page, ..)| shell.menu.has_open(page))
            .map(|(path, _, icon, name)| Preset {
                title: text(name),
                description: text(&format!("{name}_desc")),
                icon,
                href: link_to(id, path),
            })
            .collect(),
        here: link_to(id, PATH),
        plans: link_to(id, "/billing"),
        text: kept_texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "setup", &page).await)
}

impl Group {
    fn of(name: &str, icon: &'static str, steps: Vec<StepLine>) -> Self {
        let done = steps.iter().filter(|step| step.is_done).count();
        Self {
            title: text(name),
            description: text(&format!("{name}_desc")),
            icon,
            count: format!("{done}/{}", steps.len()),
            is_done: done == steps.len(),
            steps,
        }
    }
}

impl StepLine {
    fn of(step: Step, guild_id: &str) -> Self {
        let (title, why) = step_texts(
            step.key,
            step.label.into_owned(),
            Some(step.why.into_owned()),
        );
        Self {
            key: step.key,
            title,
            why,
            guide: (!step.done).then(|| step_guide(step.key)).flatten(),
            detail: step.detail.map(|detail| {
                if step.done {
                    detail.into_owned()
                } else {
                    text_with("setup_missing", &[("detail", &detail)])
                }
            }),
            is_done: step.done,
            href: link_to(guild_id, step.href),
        }
    }
}
