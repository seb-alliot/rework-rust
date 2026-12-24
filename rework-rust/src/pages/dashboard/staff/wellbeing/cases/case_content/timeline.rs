//! The notes and the journal of a case, in order.
use runique::prelude::*;

use super::{Held, follow_up::Member};
use crate::{
    cases::labels,
    saved::{CaseItem, Event, Note},
};
use pages_core::dashboard::shared::{
    people::shown_members::ShownMember,
    writing::translated_texts::{date_and_time, day, text_with},
};

/// The author of a note corrects it for this long, as the bot allows it.
const NOTE_CORRECTED_FOR: chrono::Duration = chrono::Duration::hours(48);

#[derive(Serialize)]
pub(super) struct Timeline {
    /// The latest first.
    pub(super) entries: Vec<Entry>,
    /// The colleagues a note may be told to.
    pub(super) colleagues: Vec<Member>,
}

/// A note, or something done to the case.
#[derive(Serialize)]
pub(super) struct Entry {
    pub(super) id: String,
    by: String,
    at: String,
    day: String,
    note: Option<Written>,
    /// What was done, for what isn't a note.
    done: String,
    /// The member the case was given to.
    given_to: Option<ShownMember>,
}

#[derive(Serialize)]
struct Written {
    content: String,
    edited: Option<String>,
    original: Option<String>,
    may_edit: bool,
}

/// The notes and what was done, the latest first. Writing a note is in the
/// history twice, so the entry that only says so is left out.
pub(super) fn entries(case: &CaseItem, held: &Held<'_>) -> Vec<Entry> {
    let now = Utc::now();
    let notes = case
        .notes
        .iter()
        .map(|note| (note.created_at, note_entry(note, held, &now)));
    let done = case
        .events
        .iter()
        .filter(|event| event.kind != "NOTE")
        .map(|event| (event.created_at, journal_entry(event, held)));
    let mut entries: Vec<_> = notes.chain(done).collect();
    entries.sort_by(|(one, _), (other, _)| other.cmp(one));
    entries.into_iter().map(|(_, entry)| entry).collect()
}

fn note_entry(note: &Note, held: &Held<'_>, now: &DateTime<Utc>) -> Entry {
    Entry {
        id: note.id.clone(),
        by: note.author_name.clone(),
        at: date_and_time(&note.created_at, held.zone),
        day: day(&note.created_at, held.zone),
        note: Some(Written {
            content: note.content.clone(),
            edited: note.edited_at.map(|date| {
                text_with(
                    "wb_note_edited",
                    &[("date", &date_and_time(&date, held.zone))],
                )
            }),
            original: note.original_content.clone(),
            may_edit: held.may_write
                && note.author_id == held.viewer
                && *now - note.created_at < NOTE_CORRECTED_FOR,
        }),
        done: String::new(),
        given_to: None,
    }
}

fn journal_entry(event: &Event, held: &Held<'_>) -> Entry {
    Entry {
        id: event.id.clone(),
        by: event.actor_name.clone(),
        at: date_and_time(&event.created_at, held.zone),
        day: day(&event.created_at, held.zone),
        note: None,
        done: labels::event(event, held.zone),
        given_to: event
            .to_value
            .as_deref()
            .filter(|id| event.kind == "ASSIGNEE" && !id.is_empty())
            .map(|id| held.show(id)),
    }
}
