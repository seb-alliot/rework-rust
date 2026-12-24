//! The file of a card, asked by the script of the page when a card is opened:
//! its fields, its subtasks, the cards linked to it and its thread.
mod choices;
mod links;

use chrono_tz::Tz;
use runique::prelude::{serde_json::json, *};

use super::{
    Rights,
    board::{Known, Progress},
    index::share,
    kinds::{Choice, KINDS, Kind, PRIORITIES, TASKS, link_kinds, priority, source_name},
    saved::{Assignee, Event},
    thread::{self, Line},
};
use choices::{Named, due_day, parent_choices, step_choices};
use links::{ShownLink, links_of};
use pages_core::dashboard::shared::{
    page::page_links::{link_to, query_of},
    writing::translated_texts::{text, text_with},
};

pub use links::Found;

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
