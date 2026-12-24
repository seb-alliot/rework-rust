//! A list as a board: its steps side by side, their cards under them.
use std::collections::HashMap;

use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Rights,
    index::{DEEDS, NEW},
    kinds::{Kind, Label, is_block, priority, source_name},
    saved::{Assignee, BoardAnswer, Card, Link, Step},
};
use crate::pages::dashboard::shared::{
    menu_items::MenuItem,
    page_links::query_of,
    translated_texts::{short_day, text, text_with},
};

/// The page's policy refuses the images of anyone else.
const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";

/// The steps of a list in their order, and what its cards say of one another.
pub struct Known<'a> {
    pub key: &'a str,
    pub steps: Vec<&'a Step>,
    pub cards: &'a [Card],
    pub links: &'a [Link],
}

impl<'a> Known<'a> {
    pub fn of(answer: &'a BoardAnswer, key: &'a str) -> Self {
        let mut steps: Vec<&Step> = answer.columns.iter().collect();
        steps.sort_by_key(|step| step.position);
        Self {
            key,
            steps,
            cards: &answer.items,
            links: &answer.links,
        }
    }

    /// `BOUT-12`.
    pub fn key_of(&self, card: &Card) -> String {
        format!("{}-{}", self.key, card.number)
    }

    pub fn step(&self, id: &str) -> Option<&'a Step> {
        self.steps.iter().copied().find(|step| step.id == id)
    }

    pub fn is_done(&self, card: &Card) -> bool {
        self.step(&card.column_id).is_some_and(|step| step.is_done)
    }

    pub fn card(&self, id: &str) -> Option<&'a Card> {
        self.cards.iter().find(|card| card.id == id)
    }

    pub fn children_of(&self, id: &str) -> Vec<&'a Card> {
        let under = |card: &&Card| card.parent_id.as_deref() == Some(id);
        self.cards.iter().filter(under).collect()
    }

    pub fn cards_in(&self, step: &Step) -> Vec<&'a Card> {
        let mut cards: Vec<&Card> = self
            .cards
            .iter()
            .filter(|card| card.column_id == step.id)
            .collect();
        cards.sort_by_key(|card| card.position);
        cards
    }

    /// The keys of the cards that block this one and aren't done.
    fn blockers_of(&self, id: &str) -> Vec<&'a str> {
        self.links
            .iter()
            .filter(|link| is_block(&link.kind) && link.to.id == id && !link.from.done)
            .map(|link| link.from.key.as_str())
            .collect()
    }
}

/// `2/5`, in green once everything is done.
#[derive(Serialize)]
pub struct Progress {
    text: String,
    is_complete: bool,
}

impl Progress {
    /// `None` when there is nothing to count.
    pub fn of(done: usize, total: usize) -> Option<Self> {
        (total > 0).then(|| Self {
            text: format!("{done}/{total}"),
            is_complete: done == total,
        })
    }
}

#[derive(Serialize)]
struct Badge {
    label: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Due {
    day: String,
    is_late: bool,
}

/// The card another one is a subtask of.
#[derive(Serialize)]
struct Parent {
    title: String,
    kind: Kind,
}

#[derive(Serialize)]
struct Person {
    name: String,
    /// `None` without an image of Discord: their initial is shown.
    avatar_url: Option<String>,
    initial: String,
}

impl Person {
    fn of(member: &Assignee) -> Self {
        let name = member.name();
        Self {
            name: name.to_string(),
            avatar_url: member
                .avatar_url
                .as_deref()
                .filter(|url| url.starts_with(DISCORD_IMAGES))
                .map(str::to_string),
            initial: name
                .chars()
                .next()
                .map(|letter| letter.to_uppercase().collect())
                .unwrap_or_default(),
        }
    }
}

#[derive(Serialize)]
struct ShownCard {
    id: String,
    key: String,
    kind: Kind,
    title: String,
    /// `Ouvrir la carte {title}`.
    opens: String,
    parent: Option<Parent>,
    /// The keys of the cards that block it; `None` when none does.
    blocked_by: Option<String>,
    labels: Vec<Label>,
    priority: Option<Badge>,
    due: Option<Due>,
    checks: Option<Progress>,
    subtasks: Option<Progress>,
    comments: i64,
    has_description: bool,
    estimate: Option<i64>,
    /// The module it comes from, by its name.
    source: Option<String>,
    assignee: Option<Person>,
    is_mine: bool,
    /// What the filter of the page looks into, in small letters.
    searched: String,
    menu_label: String,
    /// One item by other step, to move the card there.
    moves: Vec<MenuItem>,
}

#[derive(Serialize)]
struct ShownStep {
    id: String,
    name: String,
    is_done: bool,
    /// `3`, or `3 / 5` with a limit.
    count: String,
    /// `full` at its limit, `over` beyond; empty otherwise.
    room: &'static str,
    /// `5 cartes au plus`.
    limit_hint: String,
    /// The points of its cards; 0 when none is estimated.
    points: i64,
    cards: Vec<ShownCard>,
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
    title: String,
    /// Where it is sent.
    address: String,
    closes_to: String,
    name: String,
    limit: Option<i64>,
    is_done: bool,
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

/// What `components/doing_lists/board.html` shows.
#[derive(Serialize)]
pub struct Board {
    /// The page of the list, under which it is written.
    here: String,
    steps: Vec<ShownStep>,
    /// The list takes elements of other modules and has no card yet.
    tells_how_to_pin: bool,
}

/// What the cards of a board are drawn with.
pub struct Reader<'a> {
    /// The page of the list.
    pub here: &'a str,
    pub rights: Rights,
    /// The id of who reads the page.
    pub member_id: &'a str,
    pub zone: &'a Tz,
}

impl Board {
    pub fn of(known: &Known, modules: &[String], reader: &Reader) -> Self {
        let cards_by_id: HashMap<&str, &Card> = known
            .cards
            .iter()
            .map(|card| (card.id.as_str(), card))
            .collect();
        let steps = known
            .steps
            .iter()
            .enumerate()
            .map(|(at, step)| shown_step(known, step, at, &cards_by_id, reader))
            .collect();
        Self {
            here: reader.here.to_string(),
            steps,
            tells_how_to_pin: !modules.is_empty() && known.cards.is_empty(),
        }
    }
}

fn shown_step(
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

fn shown_card(
    known: &Known,
    card: &Card,
    step: &Step,
    cards_by_id: &HashMap<&str, &Card>,
    reader: &Reader,
) -> ShownCard {
    let key = known.key_of(card);
    let assignee = card.assignee();
    let checklist = card.checklist();
    let children = known.children_of(&card.id);
    let children_done = children.iter().filter(|child| known.is_done(child)).count();
    let blockers = known.blockers_of(&card.id);
    let parent = card
        .parent_id
        .as_deref()
        .and_then(|id| cards_by_id.get(id))
        .map(|parent| Parent {
            title: parent.title.clone(),
            kind: Kind::of(&parent.kind),
        });
    let mut searched = vec![card.title.to_lowercase(), key.to_lowercase()];
    searched.extend(card.labels.iter().map(|label| label.to_lowercase()));
    searched.extend(assignee.map(|member| member.name().to_lowercase()));
    let moves = if reader.rights.may_edit {
        known
            .steps
            .iter()
            .filter(|other| other.id != step.id)
            .map(|other| MenuItem {
                label: text_with("dl_move_to", &[("status", &other.name)]),
                icon: if other.is_done {
                    "check"
                } else {
                    "arrow-right"
                },
                sends: format!("{}/cards/{}/to/{}", reader.here, card.id, other.id),
                form: DEEDS,
                ..MenuItem::default()
            })
            .collect()
    } else {
        Vec::new()
    };
    ShownCard {
        id: card.id.clone(),
        kind: Kind::of(&card.kind),
        title: card.title.clone(),
        opens: text_with("dl_card_open", &[("title", &card.title)]),
        parent,
        blocked_by: (!step.is_done && !blockers.is_empty()).then(|| blockers.join(", ")),
        labels: card.labels.iter().map(|label| Label::of(label)).collect(),
        priority: card
            .priority
            .as_deref()
            .and_then(priority)
            .map(|(label, tone)| Badge { label, tone }),
        due: card.due_date.as_ref().map(|due| Due {
            day: short_day(
                &due.with_timezone(reader.zone)
                    .format("%Y-%m-%d")
                    .to_string(),
            ),
            is_late: *due < Utc::now() && !step.is_done,
        }),
        checks: Progress::of(
            checklist.iter().filter(|check| check.done).count(),
            checklist.len(),
        ),
        subtasks: Progress::of(children_done, children.len()),
        comments: card.thread.comments,
        has_description: card
            .description
            .as_deref()
            .is_some_and(|text| !text.is_empty()),
        estimate: card.estimate,
        source: card.source_module.as_deref().map(source_name),
        is_mine: assignee.is_some_and(|member| member.user_id == reader.member_id),
        assignee: assignee.map(Person::of),
        searched: searched.join("\n"),
        menu_label: text_with("dl_item_options", &[("title", &card.title)]),
        moves,
        key,
    }
}
