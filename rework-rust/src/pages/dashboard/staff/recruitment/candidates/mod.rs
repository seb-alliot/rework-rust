//! The candidatures the page lists: the ones the filters keep, and the one that
//! is open.
mod filters;

use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    candidate_file::{Badge, File, Reviewing},
    saved::{Candidate, Forms},
};
use filters::{ALL, PENDING, STATUSES};
use page_member_and_staff::staff_management::dates::from_now;
use pages_core::dashboard::shared::{
    forms::{form_choices::Choice, menu_items::MenuItem},
    page::{filter_links::CountedFilter, page_links::query_of},
    writing::translated_texts::{number, text, text_with},
};

pub use filters::{FORMS_TAB, View};

/// A status the page doesn't know is written as it is.
pub fn status_label(status: &str) -> String {
    let known = STATUSES.iter().find(|(known, ..)| *known == status);
    known.map_or_else(|| status.to_string(), |(_, name, _)| text(name))
}

pub fn status_badge(status: &str) -> Badge {
    let known = STATUSES.iter().find(|(known, ..)| *known == status);
    Badge {
        label: status_label(status),
        tone: known.map_or("neutral", |(.., tone)| *tone),
    }
}

/// The list and the open candidature, as `components/recruitment/board.html`
/// takes them.
#[derive(Serialize)]
pub struct Board {
    /// Whether the server has any candidature.
    is_empty: bool,
    pills: Vec<CountedFilter>,
    forms: Vec<Choice>,
    search: String,
    form: String,
    oldest_first: bool,
    export: Vec<MenuItem>,
    rows: Vec<Row>,
    none: Option<NoneKept>,
    file: Option<File>,
    /// `asked` when the member opened this candidature, `usual` when the page
    /// opened the first one: a narrow screen then shows the list.
    picked: &'static str,
}

#[derive(Serialize)]
struct Row {
    id: String,
    href: String,
    name: String,
    initial: String,
    has_notes: bool,
    about: String,
    /// Shown when the list mixes them.
    status: Option<Badge>,
    is_open: bool,
}

#[derive(Serialize)]
struct NoneKept {
    icon: &'static str,
    title: String,
    all: String,
}

impl Board {
    pub fn of(
        all: &[Candidate],
        forms: &Forms,
        view: &View,
        here: &str,
        zone: &Tz,
        reviewing: &Reviewing,
    ) -> Self {
        let kept = view.kept(all, forms);
        let asked = [&view.id, &view.then].into_iter().find_map(|id| {
            let found = kept.iter().position(|candidate| candidate.read.id == *id);
            found.filter(|_| !id.is_empty())
        });
        let open = asked.or((!kept.is_empty()).then_some(0));
        // Once it is settled, the one below takes its place, or the one above.
        let neighbour = |at: usize| {
            let below = kept.get(at + 1);
            let above = at.checked_sub(1).and_then(|above| kept.get(above));
            below.or(above).map_or("", |next| next.read.id.as_str())
        };
        let address = |id: &str, then: &str| view.address(here, &view.status, id, then);
        let rows = kept
            .iter()
            .enumerate()
            .map(|(at, candidate)| {
                let read = &candidate.read;
                let name = read.name();
                let sent = read.sent_at().map(|date| from_now(&date, zone));
                let form = forms.name(read.form()).map(String::from);
                let about: Vec<String> = [form, sent].into_iter().flatten().collect();
                Row {
                    href: address(&read.id, neighbour(at)),
                    id: read.id.clone(),
                    initial: initial_of(&name),
                    name,
                    has_notes: read.notes.as_deref().is_some_and(|notes| !notes.is_empty()),
                    about: about.join(" · "),
                    status: (view.status == ALL).then(|| status_badge(&read.status)),
                    is_open: open == Some(at),
                }
            })
            .collect();
        let count_of = |status: &str| {
            let counted = all.iter().filter(|one| one.read.status == status).count();
            number(i64::try_from(counted).unwrap_or(i64::MAX))
        };
        let pill = |status: &str, label: String, count: String| CountedFilter {
            label,
            href: view.address(here, status, &view.id, &view.then),
            count: Some(count),
            active: view.status == status,
        };
        let total = number(i64::try_from(all.len()).unwrap_or(i64::MAX));
        let mut pills = vec![pill(ALL, text("recruit_filter_all"), total)];
        pills.extend(
            STATUSES
                .iter()
                .map(|(status, ..)| pill(status, status_label(status), count_of(status))),
        );
        let mut form_ids: Vec<&str> = Vec::new();
        for candidate in all {
            let form = candidate.read.form();
            if !form.is_empty() && !form_ids.contains(&form) {
                form_ids.push(form);
            }
        }
        let is_filtered = !view.search.is_empty() || !view.form.is_empty();
        let searched = view.search.trim();
        let none = kept.is_empty().then(|| NoneKept {
            icon: if view.status == PENDING && !is_filtered {
                "inbox"
            } else {
                "list-filter"
            },
            title: if !searched.is_empty() {
                text_with("recruit_empty_search", &[("q", searched)])
            } else if view.status == PENDING {
                text("recruit_empty_pending")
            } else if view.status == ALL {
                text_with(
                    "recruit_empty_filtered",
                    &[("status", &text("recruit_filter_all"))],
                )
            } else {
                text_with(
                    "recruit_empty_filtered",
                    &[("status", &status_label(&view.status))],
                )
            },
            all: format!("{here}{}", query_of(&[("status", ALL)])),
        });
        let file = open.map(|at| {
            let back = address("", "");
            File::of(&kept[at].read, forms, zone, reviewing, back)
        });
        Self {
            is_empty: all.is_empty(),
            pills,
            forms: form_ids
                .into_iter()
                .map(|id| Choice {
                    id: id.to_string(),
                    name: forms.name_or_id(id).to_string(),
                })
                .collect(),
            search: view.search.clone(),
            form: view.form.clone(),
            oldest_first: view.oldest_first,
            export: vec![
                MenuItem {
                    label: text("an_export_csv"),
                    icon: "table",
                    href: view.export(here, "csv"),
                    ..MenuItem::default()
                },
                MenuItem {
                    label: "JSON".to_string(),
                    icon: "code",
                    href: view.export(here, "json"),
                    ..MenuItem::default()
                },
            ],
            rows,
            none,
            file,
            picked: if asked.is_some() { "asked" } else { "usual" },
        }
    }
}

fn initial_of(name: &str) -> String {
    let first = name.chars().next();
    first
        .map(|first| first.to_uppercase().collect::<String>())
        .unwrap_or_default()
}
