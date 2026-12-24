//! The cases of the other servers of the network entrusted to the member as
//! their referent there. They read and annotate them here; the cell they come
//! from keeps the rest.
use chrono_tz::Tz;
use runique::prelude::*;

use super::labels;
use crate::saved::{Customization, EntrustedCase, EntrustedItem, NetworkNote};
use pages_core::dashboard::shared::writing::translated_texts::{date_and_time, text_with};

/// As `wb_network_cases` of `components/wellbeing/network_cases.html` takes it.
#[derive(Serialize)]
pub struct Entrusted {
    title: String,
    cases: Vec<Case>,
}

#[derive(Serialize)]
struct Case {
    id: String,
    title: String,
    server: String,
    category: String,
    severity: String,
    severity_tone: &'static str,
    status: String,
    status_tone: &'static str,
}

impl Entrusted {
    /// `None` without a case: the page shows nothing of it. The categories are
    /// named as this cell names its own.
    pub fn of(cases: Vec<EntrustedCase>, custom: &Customization) -> Option<Self> {
        if cases.is_empty() {
            return None;
        }
        Some(Self {
            title: text_with(
                "wb_network_cases_title",
                &[("count", &cases.len().to_string())],
            ),
            cases: cases
                .into_iter()
                .map(|case| Case {
                    category: labels::category(custom, &case.category),
                    severity: labels::severity(&case.severity),
                    severity_tone: labels::severity_tone(&case.severity),
                    status: labels::status(&case.status),
                    status_tone: labels::status_tone(&case.status),
                    id: case.id,
                    title: case.title,
                    server: case.guild_name,
                })
                .collect(),
        })
    }
}

/// One of them opened, as `wb_entrusted_file` takes it.
#[derive(Serialize)]
pub struct EntrustedFile {
    id: String,
    about: String,
    summary: String,
    notes: Vec<ShownNote>,
}

#[derive(Serialize)]
pub struct ShownNote {
    by: String,
    content: String,
}

impl EntrustedFile {
    pub fn of(case: EntrustedItem, zone: &Tz) -> Self {
        Self {
            about: text_with("wb_network_cases_subject", &[("name", &case.subject_name)]),
            id: case.id,
            summary: case.summary,
            notes: case
                .notes
                .into_iter()
                .map(|note| ShownNote::of(note, zone))
                .collect(),
        }
    }
}

impl ShownNote {
    pub fn of(note: NetworkNote, zone: &Tz) -> Self {
        Self {
            by: format!(
                "{} · {}",
                note.author_name,
                date_and_time(&note.created_at, zone)
            ),
            content: note.content,
        }
    }
}
