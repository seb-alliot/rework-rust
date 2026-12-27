//! What opens from the planning: everything about one of its items, and what
//! can be done with it.
mod absences_and_tasks;
mod badges;
mod extras;
mod meetings_and_calls;
mod reminders;

use std::borrow::Cow;

use runique::prelude::*;

use super::{
    Rights,
    address::Address,
    answer::{Person, Task},
    clock::{Clock, duration, long_day},
    items::{Item, Layer, Source, coverage_threshold},
    views::{Answer, Face},
};
use absences_and_tasks::{Done, Length, Step, TaskFields};
use badges::Badge;
use list_pins::{PinLists, Pins};
use meetings_and_calls::Presences;
use reminders::Reminders;
use tools::{
    discord::discord_text::{Piece, pieces_named},
    forms::form_choices::Choice,
    writing::translated_texts::{text, text_with},
};

pub use badges::priority;

/// The form of the buttons that act at once: `_planning_content.html`.
pub const DEEDS: &str = "plan-deeds";

#[derive(Default, Serialize)]
pub struct Details<'a> {
    title: Cow<'a, str>,
    kind: String,
    layer: &'static str,
    icon: &'static str,
    when: String,
    badges: Vec<Badge>,
    lines: Vec<Fact>,
    /// Whose absence or task it is.
    person: Option<Face<'a>>,
    guests: Vec<Face<'a>>,
    names: Vec<&'a str>,
    description: Vec<Piece>,
    answer: Option<Answer>,
    answer_text: String,
    presences: Option<Presences<'a>>,
    steps: Vec<Step>,
    /// The box of a task.
    done: Option<Done>,
    /// Where its title is written, for who may change it.
    renames: Option<String>,
    /// How long a task takes.
    length: Option<Length>,
    /// The rest of a task, changed in its sheet.
    fields: Option<TaskFields<'a>>,
    reminders: Option<Reminders<'a>>,
    note: Option<String>,
    links: Vec<Link<'a>>,
    /// The doing lists a task is pinned in.
    pins: Option<Pins>,
    /// Everything about it, for its bubble; `None` when the bubble says it all.
    pub sheet: Option<String>,
    edit: Option<String>,
    removal: Option<Removal>,
}

#[derive(Serialize)]
struct Fact {
    icon: &'static str,
    text: String,
}

#[derive(Serialize)]
struct Link<'a> {
    label: String,
    icon: &'static str,
    href: Cow<'a, str>,
    is_outside: bool,
}

#[derive(Serialize)]
struct Removal {
    label: String,
    sends: String,
    /// `None` for a meeting: its own dialog asks what goes with it.
    question: Option<String>,
}

/// What the details are read with.
pub struct Reader<'a> {
    pub clock: Clock,
    pub rights: &'a Rights<'a>,
    pub me: Option<&'a str>,
    pub staff: &'a [&'a Person],
    /// How many minutes a task is made longer by.
    pub step: i64,
    pub channels: &'a [Choice],
    pub sees_members: bool,
    /// `None` when the member can't see the doing lists.
    pub lists: Option<&'a PinLists>,
    pub guild_id: &'a str,
    pub address: &'a Address<'a>,
}

impl<'a> Reader<'a> {
    pub fn read(&self, item: &Item<'a>) -> Details<'a> {
        let about = item.layer.about();
        let details = Details {
            title: if item.title.is_empty() {
                text(about.label).into()
            } else {
                item.title.clone()
            },
            kind: text(about.label),
            layer: about.key,
            icon: about.icon,
            when: self.when(item),
            ..Details::default()
        };
        match &item.source {
            Source::Meeting(meeting) => self.meeting(meeting, details),
            Source::Call(call) => self.call(call, details),
            Source::Absence(absence) => self.absence(absence, details),
            Source::Task(task) => self.task(task, details),
            Source::Voice(session) => Details {
                person: Some(Face::of(session.staff_member.as_ref())),
                badges: session
                    .left_at
                    .is_none()
                    .then(|| Badge::of("planning_voice_live", "success"))
                    .into_iter()
                    .collect(),
                ..details
            },
            Source::Coverage(names) => {
                let count = coverage_threshold(self.staff.len()).to_string();
                Details {
                    note: Some(text_with("planning_coverage_desc", &[("count", &count)])),
                    names: names.clone(),
                    ..details
                }
            }
            Source::Extra(extra) => self.extra(item.layer, extra, details),
        }
    }

    /// `Lundi 21 décembre · 18:00 – 19:00 · 1 h`
    fn when(&self, item: &Item) -> String {
        let clock = &self.clock;
        if let Source::Task(Task { due_date: None, .. }) = item.source {
            return text("pln_c_todo_title");
        }
        let (first, last) = (clock.date(&item.start), clock.date(&item.end));
        let day = long_day(first);
        if item.layer == Layer::Coverage {
            return day;
        }
        let start = clock.time(&item.start);
        if item.layer.is_instant() {
            return format!("{day} · {start}");
        }
        let end = clock.time(&item.end);
        if first != last {
            return format!("{day} {start} – {} {end}", long_day(last));
        }
        let length = duration(&item.start, &item.end);
        let length = if length.is_empty() {
            length
        } else {
            format!(" · {length}")
        };
        format!("{day} · {start} – {end}{length}")
    }

    fn described(&self, description: Option<&String>) -> Vec<Piece> {
        let name = |id: &str| {
            let channel = self.channels.iter().find(|channel| channel.id == id)?;
            Some(channel.name.clone())
        };
        description
            .filter(|words| !words.trim().is_empty())
            .map_or_else(Vec::new, |words| pieces_named(words, &name))
    }

    fn removal(&self, kind: &str, id: &str) -> Removal {
        Removal {
            label: text("planning_detail_delete"),
            sends: self.address.to(&format!("/{kind}/{id}/delete")),
            question: Some(text("planning_confirm_delete_item")),
        }
    }
}
