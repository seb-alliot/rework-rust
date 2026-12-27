//! `/tutoring/programs`: the objectives to acquire, by step, and the rhythm of
//! the tutorings, as `TutoringPrograms.svelte`. An objective is edited in a
//! modal the address opens: `?item={id}`, or `?item=new&step={step}`.
use runique::prelude::*;

use super::{
    Asked, Choice, PATH, Targets,
    answer::{Candidates, ConfigAnswer, Item, Items},
};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_tutoring as tutoring;
use tools::{
    answers::route_answers::read_answer,
    forms::{form_choices::Choice as Role, menu_items::MenuItem},
    page::page_links::{link_to, query_of},
    writing::translated_texts::{text, text_with},
};

/// An objective to add, in the addresses.
pub(super) const NEW: &str = "new";

/// The sections a validated objective may open, and their names.
const SECTIONS: [(&str, &str); 5] = [
    ("sanctions", "tutoring_grant_sanctions"),
    ("tickets", "nav_tickets"),
    ("recruitment", "nav_recruitment"),
    ("absences", "tutoring_grant_absences"),
    ("logs", "nav_discord_logs"),
];

#[derive(Serialize)]
pub struct Programs<'a> {
    steps: Vec<Step<'a>>,
    rhythm: Option<Rhythm>,
    /// Opens the modal for a new objective.
    add: String,
    /// Where the lengths of the rhythm are sent.
    rhythm_address: String,
    editor: Option<Editor<'a>>,
}

#[derive(Serialize)]
struct Step<'a> {
    name: &'a str,
    add: String,
    items: Vec<Row<'a>>,
}

#[derive(Serialize)]
struct Row<'a> {
    title: &'a str,
    description: Option<&'a str>,
    target: String,
    menu_id: String,
    menu_label: String,
    menu: Vec<MenuItem>,
}

#[derive(Serialize)]
struct Rhythm {
    min_test_days: i64,
    report_interval_days: i64,
    reminder_days_before: i64,
}

/// The modal of an objective.
#[derive(Serialize)]
struct Editor<'a> {
    title: String,
    /// Where the form is sent.
    address: String,
    step: &'a str,
    item_title: &'a str,
    description: &'a str,
    hierarchy: &'a str,
    grade: &'a str,
    role_ids: &'a [String],
    section: &'a str,
    /// The steps there are, for the step's suggestions.
    steps: Vec<&'a str>,
    targets: Targets<'a>,
    roles: &'a [Role],
    sections: Vec<Choice<'static>>,
    /// The page, the modal closed.
    closes_to: String,
}

/// What the bot answers for this view.
pub struct ProgramsRead {
    config: Option<ConfigAnswer>,
    /// In their order.
    items: Vec<Item>,
    candidates: Candidates,
    roles: Vec<Role>,
}

/// `None` when the bot doesn't give the objectives. `opens_editor`: with the roles
/// its modal offers.
pub async fn read(visit: &Visit, opens_editor: bool) -> Option<ProgramsRead> {
    let (config, items, candidates, roles) = tokio::join!(
        read_answer::<ConfigAnswer>(tutoring::settings::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<Items>(tutoring::objectives::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<Candidates>(tutoring::candidates::read(
            visit.engine(),
            visit.member.clone()
        )),
        async {
            if !opens_editor {
                return None;
            }
            server_choices::roles(visit).await
        },
    );
    let mut items = items?.items;
    items.sort_by_key(|item| item.sort_order);
    Some(ProgramsRead {
        config,
        items,
        candidates: candidates.unwrap_or_default(),
        roles: roles.unwrap_or_default(),
    })
}

/// The view of the server `guild_id`.
pub fn shown<'a>(guild_id: &str, read: &'a ProgramsRead, asked: &'a Asked) -> Programs<'a> {
    let here = link_to(guild_id, &format!("{PATH}/programs"));
    let mut steps: Vec<Step> = Vec::new();
    for item in &read.items {
        let row = Row::of(item, &read.candidates, &here);
        match steps.iter_mut().find(|step| step.name == item.category) {
            Some(step) => step.items.push(row),
            None => steps.push(Step {
                name: &item.category,
                add: opened_at(&here, &[("item", NEW), ("step", &item.category)]),
                items: vec![row],
            }),
        }
    }
    let editor = asked.item.as_deref().and_then(|item| {
        let editing = read.items.iter().find(|known| known.id == item);
        if editing.is_none() && item != NEW {
            return None;
        }
        Some(Editor {
            steps: steps.iter().map(|step| step.name).collect(),
            ..Editor::of(editing, read, asked, here.clone())
        })
    });
    Programs {
        steps,
        rhythm: read.config.as_ref().map(|ConfigAnswer { config }| Rhythm {
            min_test_days: config.min_test_days,
            report_interval_days: config.report_interval_days,
            reminder_days_before: config.reminder_days_before,
        }),
        add: opened_at(&here, &[("item", NEW)]),
        rhythm_address: format!("{here}/rhythm"),
        editor,
    }
}

/// The page `here` with the modal `values` ask for.
fn opened_at(here: &str, values: &[(&str, &str)]) -> String {
    format!("{here}{}", query_of(values))
}

impl<'a> Row<'a> {
    fn of(item: &'a Item, candidates: &Candidates, here: &str) -> Self {
        Self {
            title: &item.title,
            description: item.description.as_deref().filter(|text| !text.is_empty()),
            target: target_of(item, candidates),
            menu_id: format!("tu-item-{}", item.id),
            menu_label: text_with("tu_item_options", &[("title", &item.title)]),
            menu: vec![
                MenuItem {
                    label: text("common_edit"),
                    icon: "pencil",
                    href: opened_at(here, &[("item", &item.id)]),
                    ..MenuItem::default()
                },
                MenuItem {
                    label: text("common_delete"),
                    icon: "trash",
                    sends: format!("{here}/objectives/{}/delete", item.id),
                    form: "tu-item-removal",
                    tone: "danger",
                    confirms: format!(
                        "{}\n\n{}",
                        text_with("tu_item_delete_title", &[("title", &item.title)]),
                        text("tu_item_delete_desc")
                    ),
                    ..MenuItem::default()
                },
            ],
        }
    }
}

impl<'a> Editor<'a> {
    /// `editing`: the objective changed, `None` for a new one.
    fn of(
        editing: Option<&'a Item>,
        read: &'a ProgramsRead,
        asked: &'a Asked,
        here: String,
    ) -> Self {
        let written = |field: fn(&Item) -> &Option<String>| {
            let value = editing.and_then(|item| field(item).as_deref());
            value.unwrap_or_default()
        };
        Self {
            title: text(if editing.is_some() {
                "tu_item_edit"
            } else {
                "tu_item_add"
            }),
            address: format!(
                "{here}/objectives/{}",
                editing.map_or(NEW, |item| item.id.as_str())
            ),
            step: editing.map_or_else(
                || asked.step.as_deref().unwrap_or_default(),
                |item| &item.category,
            ),
            item_title: editing.map_or("", |item| &item.title),
            description: written(|item| &item.description),
            hierarchy: written(|item| &item.hierarchy_id),
            grade: written(|item| &item.grade),
            role_ids: editing.map_or(&[], |item| &item.grant_role_ids),
            section: written(|item| &item.grant_dashboard_section),
            steps: Vec::new(),
            targets: Targets::of(&read.candidates),
            roles: &read.roles,
            sections: std::iter::once(("", "common_none"))
                .chain(SECTIONS)
                .map(|(value, label)| Choice::of(value, text(label)))
                .collect(),
            closes_to: here,
        }
    }
}

/// Which tutorings the objective is for: `targetLabel`.
fn target_of(item: &Item, candidates: &Candidates) -> String {
    let hierarchy = candidates
        .hierarchies
        .iter()
        .find(|each| Some(&each.id) == item.hierarchy_id.as_ref())
        .map(|each| each.name.as_str());
    let grade = item.grade.as_deref().filter(|grade| !grade.is_empty());
    match (hierarchy, grade) {
        (Some(hierarchy), Some(grade)) => format!("{hierarchy} · {grade}"),
        (Some(only), None) | (None, Some(only)) => only.to_string(),
        (None, None) => text("tu_target_all"),
    }
}
