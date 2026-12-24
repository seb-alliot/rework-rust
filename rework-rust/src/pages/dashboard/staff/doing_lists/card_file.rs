//! The file of a card, asked by the script of the page when a card is opened:
//! its fields, its subtasks, the cards linked to it and its thread.
use std::collections::HashSet;

use chrono_tz::Tz;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{
    Rights,
    board::{Known, Progress},
    index::share,
    kinds::{
        Choice, KINDS, Kind, PRIORITIES, TASKS, link_kinds, link_label, priority, source_name,
    },
    saved::{Assignee, Card, Event, Reference},
    thread::{self, Line},
};
use crate::pages::dashboard::shared::{
    page_links::{link_to, query_of},
    translated_texts::{text, text_with},
};

/// How much of a title a choice of parent shows.
const TITLE_SHOWN: usize = 60;

/// A card named in the file: a subtask, or the other end of a link.
#[derive(Serialize)]
struct Named {
    key: String,
    kind: Kind,
    title: String,
    is_done: bool,
    /// The card, when it is of this list: the script opens it in place.
    id: Option<String>,
    /// Its page otherwise.
    href: String,
    /// The step a subtask is in.
    step: String,
}

#[derive(Serialize)]
struct ShownLink {
    /// `bloque`, `est bloquée par`…
    label: String,
    other: Named,
    /// Where it is removed.
    address: String,
    /// `Retirer le lien vers {key}`.
    remove_label: String,
}

/// A card a link can be tied to: a button of the form of the links.
#[derive(Serialize)]
pub struct Found {
    id: String,
    key: String,
    kind: Kind,
    title: String,
}

impl Found {
    pub fn of(card: &Reference) -> Self {
        Self {
            id: card.id.clone(),
            key: card.key.clone(),
            kind: Kind::of(&card.kind),
            title: card.title.clone(),
        }
    }
}

/// Where the element a card was pinned from is shown.
#[derive(Serialize)]
struct Source {
    href: String,
    /// `Ouvrir dans {source}`.
    label: String,
}

/// What `components/doing_lists/card_file.html` shows.
#[derive(Serialize)]
pub struct CardFile {
    id: String,
    key: String,
    /// Where the card is written, its comments and its links being under it.
    address: String,
    /// Where a card is added to the list, a subtask here.
    cards: String,
    may_edit: bool,
    /// The card as the bot holds it: the script fills the fields with it and
    /// sends what differs.
    saved: String,
    steps: Vec<Choice>,
    kind_choices: Vec<Choice>,
    priorities: Vec<Choice>,
    assignees: Vec<Choice>,
    /// A task of the planning always has someone.
    may_be_nobody: bool,
    parents: Vec<Choice>,
    subtasks: Vec<Named>,
    subtasks_done: Option<Progress>,
    subtasks_share: String,
    links: Vec<ShownLink>,
    link_kinds: Vec<Choice>,
    source: Option<Source>,
    /// `Dans le planning de {name}.`
    in_planning: Option<String>,
    /// What deleting it asks first.
    removal: String,
    /// `Carte attribuée à Ana, elle est dans son planning.`
    assigned: String,
    thread: Vec<Line>,
    /// The bot doesn't give the thread.
    thread_failed: bool,
    /// What removing a comment asks first.
    comment_removal: String,
}

/// Who opens the file, and where things are.
pub struct Opening<'a> {
    pub guild_id: &'a str,
    /// The page of the lists.
    pub lists: &'a str,
    pub list_id: &'a str,
    pub member_id: &'a str,
    pub rights: Rights,
    pub zone: &'a Tz,
}

impl CardFile {
    /// `None` when the list has no such card.
    pub fn of(
        known: &Known,
        card_id: &str,
        assignees: &[Assignee],
        events: Option<&[Event]>,
        opening: &Opening,
    ) -> Option<Self> {
        let card = known.card(card_id)?;
        let cards = format!("{}/{}/cards", opening.lists, opening.list_id);
        let address = format!("{cards}/{}", card.id);
        let comments = format!("{address}/comments");
        let assignee = card.assignee();
        let children = known.children_of(&card.id);
        let children_done = children.iter().filter(|child| known.is_done(child)).count();
        let source = card.source_module.as_deref();

        let mut removal = vec![
            text_with("dl_card_remove_title", &[("title", &card.title)]),
            text(if source.is_some() {
                "dl_item_remove_hint"
            } else {
                "dl_card_remove_desc"
            }),
        ];
        removal.extend(assignee.map(|member| {
            let kept = text_with("dl_card_remove_task_kept", &[("name", member.name())]);
            format!("• {kept}")
        }));

        Some(Self {
            id: card.id.clone(),
            key: known.key_of(card),
            cards,
            may_edit: opening.rights.may_edit,
            saved: json!({
                "title": card.title,
                "description": card.description,
                "priority": card.priority,
                "dueDate": due_day(card, opening.zone),
                "labels": card.labels,
                "checklist": card.checklist(),
                "type": card.kind,
                "estimate": card.estimate,
                "parentId": card.parent_id,
                "columnId": card.column_id,
                "assigneeId": assignee.map(|member| member.id.as_str()),
            })
            .to_string(),
            steps: step_choices(known),
            kind_choices: KINDS
                .iter()
                .map(|kind| Choice::of(kind, Kind::of(kind).label))
                .collect(),
            priorities: PRIORITIES
                .iter()
                .filter_map(|name| Some(Choice::of(name, priority(name)?.0)))
                .collect(),
            assignees: assignees
                .iter()
                .map(|member| Choice::of(&member.id, member.name().to_string()))
                .collect(),
            may_be_nobody: source != Some(TASKS),
            parents: parent_choices(known, card),
            subtasks_share: share(children_done as i64, children.len() as i64),
            subtasks_done: Progress::of(children_done, children.len()),
            subtasks: children
                .into_iter()
                .map(|child| Named {
                    key: known.key_of(child),
                    kind: Kind::of(&child.kind),
                    title: child.title.clone(),
                    is_done: known.is_done(child),
                    id: Some(child.id.clone()),
                    href: String::new(),
                    step: known
                        .step(&child.column_id)
                        .map(|step| step.name.clone())
                        .unwrap_or_default(),
                })
                .collect(),
            links: links_of(known, card, &address, opening.lists),
            link_kinds: link_kinds(),
            source: source
                .zip(card.source_id.as_deref())
                .and_then(|(module, id)| {
                    let href = match module {
                        "suggestions" => link_to(opening.guild_id, "/suggestions"),
                        "tickets" => format!(
                            "{}{}",
                            link_to(opening.guild_id, "/tickets"),
                            query_of(&[("ticket", id)])
                        ),
                        TASKS => link_to(opening.guild_id, "/planning"),
                        _ => return None,
                    };
                    let name = source_name(module);
                    Some(Source {
                        href,
                        label: text_with("dl_card_open_source", &[("source", &name)]),
                    })
                }),
            in_planning: (card.staff_task.is_some() && source != Some(TASKS)).then(|| {
                let name = assignee.map_or("", Assignee::name);
                text_with("dl_card_in_planning", &[("name", name)])
            }),
            removal: removal.join("\n\n"),
            assigned: text_with(
                "dl_card_assigned",
                &[("name", assignee.map_or("", Assignee::name))],
            ),
            thread: events
                .map(|events| {
                    thread::lines(
                        events,
                        &comments,
                        opening.member_id,
                        opening.rights,
                        opening.zone,
                    )
                })
                .unwrap_or_default(),
            thread_failed: events.is_none(),
            comment_removal: [
                text("dl_comment_delete_title"),
                text("dl_comment_delete_desc"),
            ]
            .join("\n\n"),
            address,
        })
    }
}

/// The day it is due where the server is, as its field holds it.
fn due_day(card: &Card, zone: &Tz) -> Value {
    let day = |due: &DateTime<Utc>| due.with_timezone(zone).format("%Y-%m-%d").to_string();
    json!(card.due_date.as_ref().map(day))
}

/// The steps, each with how full it is when it has a limit.
fn step_choices(known: &Known) -> Vec<Choice> {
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
fn parent_choices(known: &Known, card: &Card) -> Vec<Choice> {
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

/// The links of the card, seen from it: what it does to the card at the other
/// end, or what that one does to it.
fn links_of(known: &Known, card: &Card, address: &str, lists: &str) -> Vec<ShownLink> {
    let named = |other: &Reference| Named {
        key: other.key.clone(),
        kind: Kind::of(&other.kind),
        title: other.title.clone(),
        is_done: other.done,
        id: known.card(&other.id).map(|local| local.id.clone()),
        href: format!(
            "{lists}/{}{}",
            other.list_id,
            query_of(&[("card", &other.id)])
        ),
        step: String::new(),
    };
    known
        .links
        .iter()
        .filter(|link| link.from.id == card.id || link.to.id == card.id)
        .map(|link| {
            let is_outward = link.from.id == card.id;
            let other = if is_outward { &link.to } else { &link.from };
            ShownLink {
                label: link_label(&link.kind, !is_outward),
                remove_label: text_with("dl_link_remove", &[("key", &other.key)]),
                address: format!("{address}/links/{}/delete", link.id),
                other: named(other),
            }
        })
        .collect()
}
