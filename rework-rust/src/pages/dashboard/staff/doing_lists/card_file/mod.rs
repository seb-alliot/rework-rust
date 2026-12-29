//! The file of a card, asked by the script of the page when a card is opened:
//! its fields, its subtasks, the cards linked to it and its thread.
mod choices;
mod links;

use runique::chrono_tz::Tz;
use runique::prelude::{serde_json, *};

use super::{
    Rights,
    board::{Known, Progress},
    index::share,
    kinds::{Choice, KINDS, Kind, PRIORITIES, TASKS, link_kinds, priority, source_name},
    saved::{Assignee, Card, Check, Event},
    thread::{self, Line},
};
use choices::{Named, due_day, parent_choices, step_choices};
use links::{ShownLink, links_of};
use tools::{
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
/// The card as the server holds it, for the script: it sends what differs.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved<'a> {
    title: &'a str,
    description: Option<&'a str>,
    priority: Option<&'a str>,
    due_date: Option<String>,
    labels: &'a [String],
    checklist: &'a [Check],
    #[serde(rename = "type")]
    kind: &'a str,
    estimate: Option<i64>,
    parent_id: Option<&'a str>,
    column_id: &'a str,
    assignee_id: Option<&'a str>,
}

impl<'a> Saved<'a> {
    fn of(card: &'a Card, zone: &Tz) -> Self {
        Self {
            title: &card.title,
            description: card.description.as_deref(),
            priority: card.priority.as_deref(),
            due_date: due_day(card, zone),
            labels: &card.labels,
            checklist: card.checklist(),
            kind: &card.kind,
            estimate: card.estimate,
            parent_id: card.parent_id.as_deref(),
            column_id: &card.column_id,
            assignee_id: card.assignee().map(|member| member.id.as_str()),
        }
    }
}

#[derive(Serialize)]
pub struct CardFile<'a> {
    id: &'a str,
    key: String,
    /// Where the card is written, its comments and its links being under it.
    address: String,
    /// Where a card is added to the list, a subtask here.
    cards: String,
    may_edit: bool,
    /// The card as the bot holds it: the script fills the fields with it and
    /// sends what differs.
    saved: String,
    steps: Vec<Choice<'a>>,
    kind_choices: [Choice<'static>; 4],
    priorities: Vec<Choice<'static>>,
    assignees: Vec<Choice<'a>>,
    /// A task of the planning always has someone.
    may_be_nobody: bool,
    parents: Vec<Choice<'a>>,
    subtasks: Vec<Named<'a>>,
    subtasks_done: Option<Progress>,
    subtasks_share: String,
    links: Vec<ShownLink<'a>>,
    link_kinds: [Choice<'static>; 5],
    source: Option<Source>,
    /// `Dans le planning de {name}.`
    in_planning: Option<String>,
    /// What deleting it asks first.
    removal: String,
    /// `Carte attribuée à Ana, elle est dans son planning.`
    assigned: String,
    thread: Vec<Line<'a>>,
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

impl<'a> CardFile<'a> {
    /// `None` when the list has no such card.
    pub fn of(
        known: &Known<'a>,
        card_id: &str,
        assignees: &'a [Assignee],
        events: Option<&'a [Event]>,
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

        Some(Self {
            id: &card.id,
            key: known.key_of(card),
            cards,
            may_edit: opening.rights.may_edit,
            saved: serde_json::to_string(&Saved::of(card, opening.zone)).unwrap_or_default(),
            steps: step_choices(known),
            kind_choices: KINDS.map(|kind| Choice::of(kind, Kind::of(kind).label)),
            priorities: PRIORITIES
                .iter()
                .filter_map(|name| Some(Choice::of(name, priority(name)?.0)))
                .collect(),
            assignees: assignees
                .iter()
                .map(|member| Choice::of(&member.id, member.name()))
                .collect(),
            may_be_nobody: source != Some(TASKS),
            parents: parent_choices(known, card),
            subtasks_share: share(children_done as i64, children.len() as i64),
            subtasks_done: Progress::of(children_done, children.len()),
            subtasks: children.iter().map(|child| subtask(known, child)).collect(),
            links: links_of(known, card, &address, opening.lists),
            link_kinds: link_kinds(),
            source: source
                .zip(card.source_id.as_deref())
                .and_then(|(module, id)| source_of(opening.guild_id, module, id)),
            in_planning: (card.staff_task.is_some() && source != Some(TASKS)).then(|| {
                let name = assignee.map_or("", Assignee::name);
                text_with("dl_card_in_planning", &[("name", name)])
            }),
            removal: removal_question(card),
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

/// What deleting the card asks first.
fn removal_question(card: &Card) -> String {
    let mut asked = vec![
        text_with("dl_card_remove_title", &[("title", &card.title)]),
        text(if card.source_module.is_some() {
            "dl_item_remove_hint"
        } else {
            "dl_card_remove_desc"
        }),
    ];
    asked.extend(card.assignee().map(|member| {
        let kept = text_with("dl_card_remove_task_kept", &[("name", member.name())]);
        format!("• {kept}")
    }));
    asked.join("\n\n")
}

fn subtask<'a>(known: &Known<'a>, child: &'a Card) -> Named<'a> {
    Named {
        key: known.key_of(child).into(),
        kind: Kind::of(&child.kind),
        title: &child.title,
        is_done: known.is_done(child),
        id: Some(&child.id),
        href: String::new(),
        step: known.step(&child.column_id).map_or("", |step| &step.name),
    }
}

/// Where the card comes from; `None` for a module without a page.
fn source_of(guild_id: &str, module: &str, id: &str) -> Option<Source> {
    let href = match module {
        "suggestions" => link_to(guild_id, "/suggestions"),
        "tickets" => format!(
            "{}{}",
            link_to(guild_id, "/tickets"),
            query_of(&[("ticket", id)])
        ),
        TASKS => link_to(guild_id, "/planning"),
        _ => return None,
    };
    let name = source_name(module);
    Some(Source {
        href,
        label: text_with("dl_card_open_source", &[("source", &name)]),
    })
}
