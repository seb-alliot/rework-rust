//! A card as the board shows it.
use std::collections::HashMap;

use runique::prelude::*;

use super::{Progress, Reader, known::Known};
use crate::{
    index::DEEDS,
    kinds::{Kind, Label, priority, source_name},
    saved::{Assignee, Card, Step},
};
use pages_core::dashboard::shared::{
    forms::menu_items::MenuItem,
    writing::translated_texts::{short_day, text_with},
};

/// The page's policy refuses the images of anyone else.
const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";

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
pub(super) struct ShownCard {
    pub(super) id: String,
    pub(super) key: String,
    pub(super) kind: Kind,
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
    pub(super) estimate: Option<i64>,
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

pub(super) fn shown_card(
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
