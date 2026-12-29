//! What the fields of a card offer: its steps, its parents.
use std::{borrow::Cow, collections::HashSet};

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::links::TITLE_SHOWN;
use crate::{
    board::Known,
    kinds::{Choice, Kind},
    saved::Card,
};

/// A card named in the file: a subtask, or the other end of a link.
#[derive(Serialize)]
pub(super) struct Named<'a> {
    pub(super) key: Cow<'a, str>,
    pub(super) kind: Kind,
    pub(super) title: &'a str,
    pub(super) is_done: bool,
    /// The card, when it is of this list: the script opens it in place.
    pub(super) id: Option<&'a str>,
    /// Its page otherwise.
    pub(super) href: String,
    /// The step a subtask is in.
    pub(super) step: &'a str,
}

/// The day it is due where the server is, as its field holds it.
pub(super) fn due_day(card: &Card, zone: &Tz) -> Option<String> {
    let day = |due: &DateTime<Utc>| due.with_timezone(zone).format("%Y-%m-%d").to_string();
    card.due_date.as_ref().map(day)
}

/// The steps, each with how full it is when it has a limit.
pub(super) fn step_choices<'a>(known: &Known<'a>) -> Vec<Choice<'a>> {
    known
        .steps
        .iter()
        .map(|step| {
            let label: Cow<str> = match step.wip_limit.filter(|limit| *limit > 0) {
                Some(limit) => {
                    let held = known.cards_in(step).len();
                    format!("{} ({held}/{limit})", step.name).into()
                }
                None => Cow::Borrowed(&step.name),
            };
            Choice::of(&step.id, label)
        })
        .collect()
}

/// The cards this one can go under: neither itself nor what is under it.
pub(super) fn parent_choices<'a>(known: &Known<'a>, card: &'a Card) -> Vec<Choice<'a>> {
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
