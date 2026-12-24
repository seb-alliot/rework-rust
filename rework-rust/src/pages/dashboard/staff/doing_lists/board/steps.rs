//! A step of the board, its menu and the form that changes it.
use std::collections::HashMap;

use runique::prelude::*;

use super::{
    Reader,
    cards::{ShownCard, shown_card},
    known::Known,
};
use crate::{
    index::{DEEDS, NEW},
    saved::{Card, Step},
};
use pages_core::dashboard::shared::{
    forms::menu_items::MenuItem,
    page::page_links::query_of,
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub(super) struct ShownStep {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) is_done: bool,
    /// `3`, or `3 / 5` with a limit.
    count: String,
    /// `full` at its limit, `over` beyond; empty otherwise.
    room: &'static str,
    /// `5 cartes au plus`.
    limit_hint: String,
    /// The points of its cards; 0 when none is estimated.
    points: i64,
    pub(super) cards: Vec<ShownCard>,
    /// How many cards it holds, and how many it takes: the script refuses a
    /// card dropped in a full step.
    held: usize,
    limit: Option<i64>,
    /// `L'étape « {name} » est pleine ({limit} au plus).`
    full: String,
    menu_label: String,
    menu: Vec<MenuItem>,
}

/// The form of a step, new or changed.
#[derive(Serialize)]
pub struct StepForm {
    pub(super) title: String,
    /// Where it is sent.
    address: String,
    closes_to: String,
    pub(super) name: String,
    limit: Option<i64>,
    pub(super) is_done: bool,
}

impl StepForm {
    /// The form of the step `id` of the list at `here`, or of a new one; `None` for a
    /// step the list doesn't have.
    pub fn of(known: &Known, id: &str, here: &str) -> Option<Self> {
        let step = match id {
            NEW => None,
            id => Some(known.step(id)?),
        };
        Some(Self {
            title: text(match step {
                Some(_) => "dl_column_edit",
                None => "dl_column_add",
            }),
            address: match step {
                Some(step) => format!("{here}/steps/{}", step.id),
                None => format!("{here}/steps"),
            },
            closes_to: here.to_string(),
            name: step.map(|step| step.name.clone()).unwrap_or_default(),
            limit: step.and_then(|step| step.wip_limit),
            is_done: step.is_some_and(|step| step.is_done),
        })
    }
}

pub(super) fn shown_step(
    known: &Known,
    step: &Step,
    at: usize,
    cards_by_id: &HashMap<&str, &Card>,
    reader: &Reader,
) -> ShownStep {
    let cards = known.cards_in(step);
    let held = cards.len();
    let limit = step.wip_limit.filter(|limit| *limit > 0);
    let room = match limit {
        Some(limit) if held as i64 > limit => "over",
        Some(limit) if held as i64 >= limit => "full",
        _ => "",
    };
    let written_limit = limit.map(|limit| limit.to_string()).unwrap_or_default();
    ShownStep {
        id: step.id.clone(),
        name: step.name.clone(),
        is_done: step.is_done,
        count: match limit {
            Some(limit) => format!("{held} / {limit}"),
            None => held.to_string(),
        },
        room,
        limit_hint: match limit {
            Some(_) => text_with("dl_column_limit_hint", &[("limit", &written_limit)]),
            None => String::new(),
        },
        points: cards.iter().filter_map(|card| card.estimate).sum(),
        held,
        limit,
        full: text_with(
            "dl_column_full",
            &[("name", &step.name), ("limit", &written_limit)],
        ),
        menu_label: text_with("dl_column_options", &[("name", &step.name)]),
        menu: if reader.rights.may_edit {
            step_menu(known, step, at, held, reader.here)
        } else {
            Vec::new()
        },
        cards: cards
            .into_iter()
            .map(|card| shown_card(known, card, step, cards_by_id, reader))
            .collect(),
    }
}

/// Changes the step, moves it among the others, or deletes it: its cards then
/// go to the first of the other steps.
fn step_menu(known: &Known, step: &Step, at: usize, held: usize, here: &str) -> Vec<MenuItem> {
    let mut items = vec![MenuItem {
        label: text("dl_column_edit"),
        icon: "pencil",
        href: format!("{here}{}", query_of(&[("step", &step.id)])),
        ..MenuItem::default()
    }];
    let moved_to = |to: usize| format!("{here}/steps/{}/to/{to}", step.id);
    if at > 0 {
        items.push(MenuItem {
            label: text("dl_column_move_left"),
            icon: "arrow-left",
            sends: moved_to(at - 1),
            form: DEEDS,
            ..MenuItem::default()
        });
    }
    if at + 1 < known.steps.len() {
        items.push(MenuItem {
            label: text("dl_column_move_right"),
            icon: "arrow-right",
            sends: moved_to(at + 1),
            form: DEEDS,
            ..MenuItem::default()
        });
    }
    if let Some(target) = known.steps.iter().find(|other| other.id != step.id) {
        let mut asked = vec![
            text_with("dl_column_delete_title", &[("name", &step.name)]),
            text("dl_column_delete_desc"),
        ];
        if held > 0 {
            let impact = text_with(
                "dl_column_delete_impact",
                &[("count", &held.to_string()), ("target", &target.name)],
            );
            asked.push(format!("• {impact}"));
        }
        items.push(MenuItem {
            label: text("common_delete"),
            icon: "trash-2",
            sends: format!(
                "{here}/steps/{}/delete{}",
                step.id,
                query_of(&[("moveTo", &target.id)])
            ),
            form: DEEDS,
            confirms: asked.join("\n\n"),
            tone: "danger",
            ..MenuItem::default()
        });
    }
    items
}
