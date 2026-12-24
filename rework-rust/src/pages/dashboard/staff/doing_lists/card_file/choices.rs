//! What the fields of a card offer: its steps, its parents.
use std::collections::HashSet;

use chrono_tz::Tz;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::links::TITLE_SHOWN;
use crate::{
    board::Known,
    kinds::{Choice, Kind},
    saved::Card,
};

/// A card named in the file: a subtask, or the other end of a link.
#[derive(Serialize)]
pub(super) struct Named {
    pub(super) key: String,
    pub(super) kind: Kind,
    pub(super) title: String,
    pub(super) is_done: bool,
    /// The card, when it is of this list: the script opens it in place.
    pub(super) id: Option<String>,
    /// Its page otherwise.
    pub(super) href: String,
    /// The step a subtask is in.
    pub(super) step: String,
}

/// The day it is due where the server is, as its field holds it.
pub(super) fn due_day(card: &Card, zone: &Tz) -> Value {
    let day = |due: &DateTime<Utc>| due.with_timezone(zone).format("%Y-%m-%d").to_string();
    json!(card.due_date.as_ref().map(day))
}

/// The steps, each with how full it is when it has a limit.
pub(super) fn step_choices(known: &Known) -> Vec<Choice> {
    known
        .steps
        .iter()
        .map(|step| {
            let label = match step.wip_limit.filter(|limit| *limit > 0) {
                Some(limit) => {
                    let held = known.cards_in(step).len();
                    format!("{} ({held}/{limit})", step.name)
                }
                None => step.name.clone(),
            };
            Choice::of(&step.id, label)
        })
        .collect()
}

/// The cards this one can go under: neither itself nor what is under it.
pub(super) fn parent_choices(known: &Known, card: &Card) -> Vec<Choice> {
    let mut refused = HashSet::from([card.id.as_str()]);
    let mut waiting = vec![card.id.as_str()];
    while let Some(id) = waiting.pop() {
        for child in known.children_of(id) {
            if refused.insert(child.id.as_str()) {
                waiting.push(child.id.as_str());
            }
        }
    }
    let mut cards: Vec<&Card> = known
        .cards
        .iter()
        .filter(|other| !refused.contains(other.id.as_str()))
        .collect();
    cards.sort_by_key(|other| other.number);
    cards
        .into_iter()
        .map(|other| {
            let title: String = other.title.chars().take(TITLE_SHOWN).collect();
            Choice::of(&other.id, format!("{} · {title}", known.key_of(other)))
        })
        .collect()
}
