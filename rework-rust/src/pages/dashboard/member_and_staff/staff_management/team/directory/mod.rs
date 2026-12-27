//! The staff, by pole or as one list. The script of the page folds the poles and
//! goes from one view to the other: each member is written in every pole they
//! are in, once as their own.
mod tree;

use runique::prelude::*;

use super::person::{People, Person};
use crate::staff_management::{
    Asked, Tab, address,
    answer::{Member, Metric},
};
use base_writing::format::name_sort_key;
use tools::{
    forms::form_choices::SelectOption,
    page::filter_links::CountedFilter,
    writing::translated_texts::{number, text, text_with},
};
use tree::{PoleRow, Tree};

const EVERYONE: &str = "all";

const BY_GRADE: &str = "grade";

/// The section of who is in no pole.
const NO_POLE: &str = "none";

/// What the list is asked for: its address keeps it.
pub struct View<'a> {
    pub guild_id: &'a str,
    query: &'a str,
    filter: &'static str,
    sort: &'static str,
}

impl<'a> View<'a> {
    pub fn of(guild_id: &'a str, asked: &'a Asked) -> Self {
        let known = |asked: &Option<String>, names: &[&'static str], usual: &'static str| {
            let mut names = names.iter().copied();
            names
                .find(|name| asked.as_deref() == Some(name))
                .unwrap_or(usual)
        };
        Self {
            guild_id,
            query: asked.q.as_deref().unwrap_or_default().trim(),
            filter: known(
                &asked.filter,
                &["active", "suspended", "tutors", "warned"],
                EVERYONE,
            ),
            sort: known(&asked.sort, &["name", "tenure", "activity"], BY_GRADE),
        }
    }

    /// The list as it is, with `opened` over it.
    pub fn address(&self, opened: &[(&str, &str)]) -> String {
        self.with(self.filter, opened)
    }

    fn with(&self, filter: &str, opened: &[(&str, &str)]) -> String {
        let mut asked = vec![
            ("filter", if filter == EVERYONE { "" } else { filter }),
            ("q", self.query),
            ("sort", if self.sort == BY_GRADE { "" } else { self.sort }),
        ];
        asked.extend(opened);
        address(self.guild_id, Tab::Members, &asked)
    }

    /// `searched`: the query in lower case.
    fn holds(&self, member: &Member, searched: &str) -> bool {
        let says = [
            Some(&member.name()),
            member.username.as_ref(),
            member.user_tag.as_ref(),
            Some(&member.user_id),
            Some(&member.grade),
        ]
        .into_iter()
        .flatten()
        .any(|written| written.to_lowercase().contains(searched));
        says && is_in(member, self.filter)
    }

    fn sort(&self, members: &mut [&Member], people: &People) {
        members.sort_by_cached_key(|member| name_sort_key(&member.name()));
        match self.sort {
            "name" => {}
            "tenure" => members.sort_by_key(|member| member.joined_staff_at),
            "activity" => members.sort_by(|one, other| {
                let active = |member| {
                    let metric: Option<&Metric> = people.metric(member);
                    metric.map_or(0.0, |metric| metric.avg30d)
                };
                active(other).total_cmp(&active(one))
            }),
            _ => members.sort_by_key(|member| people.organisation.place_of(&member.grade)),
        }
    }
}

fn is_in(member: &Member, filter: &str) -> bool {
    match filter {
        "active" => member.suspended_at.is_none(),
        "suspended" => member.suspended_at.is_some(),
        "tutors" => member.is_tutor,
        "warned" => member.warnings() > 0,
        _ => true,
    }
}

/// As `components/staff/directory.html` takes it.
#[derive(Serialize)]
pub struct Directory {
    query: String,
    filter: &'static str,
    filters: Vec<CountedFilter>,
    sorts: Vec<SelectOption>,
    address: String,
    adds: bool,
    has_poles: bool,
    /// The server has no staff at all.
    is_empty: bool,
    people: Vec<Person>,
    rows: Vec<Row>,
    showing: String,
}

/// A pole, or the member at `person` in the people.
#[derive(Default, Serialize)]
struct Row {
    /// The poles around it, by their ids: it is hidden with any of them.
    under: String,
    pole: Option<PoleRow>,
    person: usize,
    /// The member is already in the pole of their grade.
    is_again: bool,
}

impl Directory {
    pub fn of(people: &People) -> Self {
        let view = people.view;
        let all: Vec<_> = people.staff.active().collect();
        let searched = view.query.to_lowercase();
        let mut shown: Vec<_> = all
            .iter()
            .copied()
            .filter(|member| view.holds(member, &searched))
            .collect();
        view.sort(&mut shown, people);
        let filters = [
            (EVERYONE, "common_all"),
            ("active", "sx_filter_active"),
            ("suspended", "sx_filter_suspended"),
            ("tutors", "sx_filter_tutors"),
            ("warned", "sx_filter_warned"),
        ]
        .into_iter()
        .filter_map(|(each, label)| {
            let count = all.iter().filter(|member| is_in(member, each)).count();
            let is_shown = count > 0 || matches!(each, EVERYONE | "active") || each == view.filter;
            is_shown.then(|| CountedFilter {
                label: text(label),
                href: view.with(each, &[]),
                count: Some(number(count as i64)),
                active: each == view.filter,
            })
        })
        .collect();
        let sorts = [
            (BY_GRADE, "sx_sort_grade"),
            ("name", "sx_sort_name"),
            ("tenure", "sx_sort_tenure"),
            ("activity", "sx_sort_activity"),
        ]
        .into_iter()
        .map(|(each, label)| SelectOption {
            value: each.to_string(),
            label: text_with("sx_sort_by", &[("what", &text(label))]),
            picked: each == view.sort,
        })
        .collect();
        Self {
            query: view.query.to_string(),
            filter: view.filter,
            filters,
            sorts,
            address: address(view.guild_id, Tab::Members, &[]),
            adds: people.staff.rights.writes_directory,
            has_poles: !people.organisation.poles.is_empty(),
            is_empty: all.is_empty(),
            showing: text_with(
                "sx_showing",
                &[
                    ("shown", &number(shown.len() as i64)),
                    ("total", &number(all.len() as i64)),
                ],
            ),
            rows: Tree::of(people.organisation, &shown).rows(),
            people: shown
                .into_iter()
                .map(|member| people.show(member))
                .collect(),
        }
    }
}
