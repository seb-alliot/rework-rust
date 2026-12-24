//! `/tutoring/programs`: the objectives to acquire, by step, and the rhythm of
//! the tutorings, as `TutoringPrograms.svelte`. An objective is edited in a
//! modal the address opens: `?item={id}`, or `?item=new&step={step}`.
use runique::prelude::*;

use super::{
    Asked, Choice, PATH, Targets,
    answer::{Candidates, ConfigAnswer, Item, Items},
};
use guild_tutoring as tutoring;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    forms::{
        form_choices::{self, Choice as Role},
        menu_items::MenuItem,
    },
    page::{
        member_visit::Visit,
        page_links::{link_to, query_of},
    },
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
pub struct Programs {
    steps: Vec<Step>,
    rhythm: Option<Rhythm>,
    /// Opens the modal for a new objective.
    add: String,
    /// Where the lengths of the rhythm are sent.
    rhythm_address: String,
    editor: Option<Editor>,
}

#[derive(Serialize)]
struct Step {
    name: String,
    add: String,
    items: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    title: String,
    description: Option<String>,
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
struct Editor {
    title: String,
    /// Where the form is sent.
    address: String,
    step: String,
    item_title: String,
    description: String,
    hierarchy: String,
    grade: String,
    role_ids: Vec<String>,
    section: String,
    /// The steps there are, for the step's suggestions.
    steps: Vec<String>,
    targets: Targets,
    roles: Vec<Role>,
    sections: Vec<Choice>,
    /// The page, the modal closed.
    closes_to: String,
}

pub async fn load(visit: &Visit, asked: &Asked) -> Option<Programs> {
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
        form_choices::roles(visit),
    );
    let mut items = items?.items;
    items.sort_by_key(|item| item.sort_order);
    let candidates = candidates.unwrap_or_default();
    let id = visit.guild_id();
    let here = format!("{PATH}/programs");
    let address = |item: &str, step: Option<&str>| {
        let mut values = vec![("item", item)];
        values.extend(step.map(|step| ("step", step)));
        link_to(id, &format!("{here}{}", query_of(&values)))
    };
    let mut steps: Vec<Step> = Vec::new();
    for item in &items {
        let row = Row {
            title: item.title.clone(),
            description: item.description.clone().filter(|text| !text.is_empty()),
            target: target_of(item, &candidates),
            menu_id: format!("tu-item-{}", item.id),
            menu_label: text_with("tu_item_options", &[("title", &item.title)]),
            menu: vec![
                MenuItem {
                    label: text("common_edit"),
                    icon: "pencil",
                    href: address(&item.id, None),
                    ..MenuItem::default()
                },
                MenuItem {
                    label: text("common_delete"),
                    icon: "trash",
                    sends: format!("{}/objectives/{}/delete", link_to(id, &here), item.id),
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
        };
        match steps.iter_mut().find(|step| step.name == item.category) {
            Some(step) => step.items.push(row),
            None => steps.push(Step {
                name: item.category.clone(),
                add: address(NEW, Some(&item.category)),
                items: vec![row],
            }),
        }
    }
    let editor = asked
        .item
        .as_deref()
        .and_then(|asked_item| {
            let editing = items.iter().find(|item| item.id == asked_item);
            (editing.is_some() || asked_item == NEW).then_some(editing)
        })
        .map(|editing| Editor {
            title: text(if editing.is_some() {
                "tu_item_edit"
            } else {
                "tu_item_add"
            }),
            address: format!(
                "{}/objectives/{}",
                link_to(id, &here),
                editing.map_or(NEW, |item| item.id.as_str())
            ),
            step: editing.map_or_else(
                || asked.step.clone().unwrap_or_default(),
                |item| item.category.clone(),
            ),
            item_title: editing.map(|item| item.title.clone()).unwrap_or_default(),
            description: editing
                .and_then(|item| item.description.clone())
                .unwrap_or_default(),
            hierarchy: editing
                .and_then(|item| item.hierarchy_id.clone())
                .unwrap_or_default(),
            grade: editing
                .and_then(|item| item.grade.clone())
                .unwrap_or_default(),
            role_ids: editing
                .map(|item| item.grant_role_ids.clone())
                .unwrap_or_default(),
            section: editing
                .and_then(|item| item.grant_dashboard_section.clone())
                .unwrap_or_default(),
            steps: steps.iter().map(|step| step.name.clone()).collect(),
            targets: Targets::of(&candidates),
            roles: roles.clone().unwrap_or_default(),
            sections: std::iter::once(Choice::of("", text("common_none")))
                .chain(
                    SECTIONS
                        .iter()
                        .map(|(value, label)| Choice::of(*value, text(label))),
                )
                .collect(),
            closes_to: link_to(id, &here),
        });
    Some(Programs {
        steps,
        rhythm: config.map(|ConfigAnswer { config }| Rhythm {
            min_test_days: config.min_test_days,
            report_interval_days: config.report_interval_days,
            reminder_days_before: config.reminder_days_before,
        }),
        add: address(NEW, None),
        rhythm_address: format!("{}/rhythm", link_to(id, &here)),
        editor,
    })
}

/// Which tutorings the objective is for: `targetLabel`.
fn target_of(item: &Item, candidates: &Candidates) -> String {
    let hierarchy = candidates
        .hierarchies
        .iter()
        .find(|each| Some(&each.id) == item.hierarchy_id.as_ref())
        .map(|each| each.name.clone());
    let grade = item.grade.clone().filter(|grade| !grade.is_empty());
    if hierarchy.is_none() && grade.is_none() {
        return text("tu_target_all");
    }
    [hierarchy, grade]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
}
