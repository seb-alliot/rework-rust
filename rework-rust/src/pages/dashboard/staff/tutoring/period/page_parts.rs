//! The parts of the page of a tutoring, as its template reads them.
use runique::prelude::*;

use crate::{Badge, Choice, Targets};

#[derive(Serialize)]
pub(super) struct Step {
    pub(super) title: String,
    pub(super) items: Vec<ObjectiveRow>,
}

#[derive(Serialize)]
pub(super) struct ObjectiveRow {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) description: Option<String>,
    pub(super) state: &'static str,
    pub(super) label: String,
    pub(super) tone: &'static str,
    pub(super) is_acquired: bool,
}

#[derive(Serialize)]
pub(super) struct Missions {
    pub(super) list: Option<MissionList>,
    /// Who coaches may make the list.
    pub(super) may_create: bool,
}

#[derive(Serialize)]
pub(super) struct MissionList {
    pub(super) open: String,
    pub(super) open_label: String,
    pub(super) items: Vec<MissionRow>,
}

#[derive(Serialize)]
pub(super) struct MissionRow {
    pub(super) href: String,
    pub(super) key: String,
    pub(super) title: String,
    pub(super) column: String,
    pub(super) done: bool,
}

#[derive(Serialize)]
pub(super) struct Logbook {
    pub(super) hint: String,
    pub(super) may_write: bool,
    pub(super) entries: Vec<Entry>,
}

#[derive(Serialize)]
pub(super) struct Entry {
    pub(super) day: String,
    pub(super) content: String,
}

#[derive(Serialize)]
pub(super) struct Ready {
    pub(super) icon: &'static str,
    pub(super) tone: &'static str,
    pub(super) label: String,
}

#[derive(Serialize)]
pub(super) struct ReportRow {
    pub(super) badge: Badge,
    pub(super) by: String,
    pub(super) content: String,
}

#[derive(Serialize)]
pub(super) struct AbsenceRow {
    pub(super) dates: String,
    pub(super) reason: String,
}

#[derive(Serialize)]
pub(super) struct EditForm {
    pub(super) mentors: Vec<Choice>,
    pub(super) mentor: String,
    pub(super) targets: Targets,
    pub(super) hierarchy: String,
    pub(super) grade: String,
    pub(super) duration: i64,
}
