//! The parts of the page of a tutoring, as its template reads them.
use runique::prelude::*;

use crate::{Badge, Choice, Targets};

#[derive(Serialize)]
pub(super) struct Step<'a> {
    pub(super) title: String,
    pub(super) items: Vec<ObjectiveRow<'a>>,
}

#[derive(Serialize)]
pub(super) struct ObjectiveRow<'a> {
    pub(super) id: &'a str,
    pub(super) title: &'a str,
    pub(super) description: Option<&'a str>,
    pub(super) state: &'static str,
    pub(super) label: String,
    pub(super) tone: &'static str,
    pub(super) is_acquired: bool,
}

#[derive(Serialize)]
pub(super) struct Missions<'a> {
    pub(super) list: Option<MissionList<'a>>,
    /// Who coaches may make the list.
    pub(super) may_create: bool,
}

#[derive(Serialize)]
pub(super) struct MissionList<'a> {
    pub(super) open: String,
    pub(super) open_label: String,
    pub(super) items: Vec<MissionRow<'a>>,
}

#[derive(Serialize)]
pub(super) struct MissionRow<'a> {
    pub(super) href: String,
    pub(super) key: &'a str,
    pub(super) title: &'a str,
    pub(super) column: &'a str,
    pub(super) done: bool,
}

#[derive(Serialize)]
pub(super) struct Logbook<'a> {
    pub(super) hint: String,
    pub(super) may_write: bool,
    pub(super) entries: Vec<Entry<'a>>,
}

#[derive(Serialize)]
pub(super) struct Entry<'a> {
    pub(super) day: String,
    pub(super) content: &'a str,
}

#[derive(Serialize)]
pub(super) struct Ready {
    pub(super) icon: &'static str,
    pub(super) tone: &'static str,
    pub(super) label: String,
}

#[derive(Serialize)]
pub(super) struct ReportRow<'a> {
    pub(super) badge: Badge,
    pub(super) by: String,
    pub(super) content: &'a str,
}

#[derive(Serialize)]
pub(super) struct AbsenceRow<'a> {
    pub(super) dates: String,
    pub(super) reason: &'a str,
}

#[derive(Serialize)]
pub(super) struct EditForm<'a> {
    pub(super) mentors: Vec<Choice<'a>>,
    pub(super) mentor: &'a str,
    pub(super) targets: Targets<'a>,
    pub(super) hierarchy: &'a str,
    pub(super) grade: &'a str,
    pub(super) duration: i64,
}
