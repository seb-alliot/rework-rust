//! The parts of the view, as its template reads them.
use runique::prelude::*;

use pages_core::dashboard::shared::{
    forms::form_choices::Choice, people::shown_members::ShownMember,
};

/// What `components/analytics/ghosts.html` shows.
#[derive(Serialize)]
pub struct Ghosts {
    pub(super) computed: String,
    pub(super) may_manage: bool,
    /// Where the page previews a cleanup: `…/ghost-members`.
    pub(super) api: String,
    /// Where it writes.
    pub(super) here: String,
    pub(super) tiles: Vec<Tile>,
    pub(super) settings: Option<SettingsForm>,
    /// Sent with a cleanup, as the form holds it.
    pub(super) prune_reason: String,
    pub(super) members_count: String,
    pub(super) filters: Vec<Filter>,
    pub(super) search: SearchForm,
    pub(super) rows: Vec<Row>,
    pub(super) page_of: String,
    pub(super) previous: Option<String>,
    pub(super) next: Option<String>,
    pub(super) runs: Vec<Run>,
    pub(super) targets: Vec<Target>,
}

#[derive(Serialize)]
pub(super) struct Tile {
    pub(super) label: String,
    pub(super) description: String,
    pub(super) color: &'static str,
    pub(super) icon: &'static str,
    pub(super) count: String,
    /// In percent of all the members, rounded.
    pub(super) share: i64,
    pub(super) href: String,
    pub(super) active: bool,
}

#[derive(Serialize)]
pub(super) struct SettingsForm {
    pub(super) enabled: bool,
    pub(super) numbers: Vec<NumberField>,
    pub(super) protect_staff: bool,
    pub(super) protect_boosters: bool,
    pub(super) roles: Vec<Choice>,
    pub(super) protected_roles: Vec<String>,
}

#[derive(Serialize)]
pub(super) struct NumberField {
    pub(super) name: &'static str,
    pub(super) label: String,
    pub(super) help: String,
    pub(super) min: i64,
    pub(super) max: i64,
    pub(super) value: i64,
}

#[derive(Serialize)]
pub(super) struct Filter {
    pub(super) label: String,
    pub(super) href: String,
    pub(super) active: bool,
    /// Its own colour when picked; empty for « all ».
    pub(super) color: &'static str,
}

#[derive(Serialize)]
pub(super) struct SearchForm {
    pub(super) action: String,
    pub(super) kept: Vec<crate::tools::filters::Field>,
    pub(super) status: String,
    pub(super) value: String,
}

#[derive(Serialize)]
pub(super) struct Row {
    pub(super) member: ShownMember,
    pub(super) status: String,
    pub(super) color: &'static str,
    pub(super) last_message: String,
    pub(super) last_silent: String,
    pub(super) messages: String,
    pub(super) voice: String,
    pub(super) protections: Vec<String>,
}

#[derive(Serialize)]
pub(super) struct Run {
    pub(super) status: String,
    /// `success`, `warning` or `error`.
    pub(super) tone: &'static str,
    pub(super) entry: String,
    pub(super) by: String,
}

#[derive(Serialize)]
pub(super) struct Target {
    pub(super) id: &'static str,
    pub(super) label: String,
    pub(super) color: &'static str,
    pub(super) picked: bool,
}
