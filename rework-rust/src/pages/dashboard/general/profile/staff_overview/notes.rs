//! What the managers wrote.
use chrono_tz::Tz;
use runique::prelude::*;

use super::Heading;
use crate::{
    dates::day_or_dash,
    saved::{Note, filled},
};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// The kinds of a manager's note, the first being the usual one.
pub(super) const NOTE_KINDS: [(&str, &str); 4] = [
    ("NOTE", "pf_report_cat_note"),
    ("PRAISE", "pf_report_cat_praise"),
    ("WARNING", "pf_report_cat_warning"),
    ("FOLLOWUP", "pf_report_cat_followup"),
];

#[derive(Serialize)]
pub(super) struct Notes {
    pub(super) lines: Vec<NoteLine>,
    pub(super) kinds: Vec<NoteKind>,
    /// The Discord id of the member they are about.
    pub(super) about: String,
}

#[derive(Serialize)]
pub(super) struct NoteKind {
    pub(super) value: &'static str,
    pub(super) label: String,
}

#[derive(Serialize)]
pub(super) struct NoteLine {
    /// Its kind and its title, for a note that has one of them.
    heading: Option<Heading>,
    pub(super) content: String,
    said: String,
    pub(super) id: String,
}

pub(super) fn note_line(note: &Note, zone: &Tz) -> NoteLine {
    let kind = note.category.as_deref().unwrap_or("NOTE");
    let title = filled(&note.title);
    let author = note.author.as_ref();
    let author = author
        .and_then(|author| filled(&author.username))
        .map_or_else(|| text("pf_a_manager"), str::to_string);
    NoteLine {
        heading: (kind != "NOTE" || title.is_some()).then(|| Heading {
            kind: NOTE_KINDS
                .iter()
                .find(|(value, _)| *value == kind)
                .map(|(_, label)| text(label))
                .unwrap_or_default(),
            title: title.unwrap_or_default().to_string(),
        }),
        content: note.content.clone().unwrap_or_default(),
        said: text_with(
            "pf_posted_on",
            &[
                ("date", &day_or_dash(note.created_at.as_ref(), zone)),
                ("author", &author),
            ],
        ),
        id: note.id.clone(),
    }
}
