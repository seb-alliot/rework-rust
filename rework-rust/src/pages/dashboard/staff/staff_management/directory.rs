//! The staff, by pole or as one list. The script of the page folds the poles and
//! goes from one view to the other: each member is written in every pole they
//! are in, once as their own.
use std::collections::{HashMap, HashSet};

use runique::prelude::*;

use super::{
    Asked, Tab, address,
    answer::{Member, Metric},
    organisation::{Organisation, Pole, PoleLook},
    person::{People, Person},
    warnings::Filter,
};
use crate::common::format::name_sort_key;
use crate::pages::dashboard::shared::{
    form_choices::SelectOption,
    translated_texts::{number, text, text_with},
};

const EVERYONE: &str = "all";
const BY_GRADE: &str = "grade";
/// The section of who is in no pole.
const NO_POLE: &str = "none";

/// What the list is asked for: its address keeps it.
pub struct View<'a> {
    guild_id: &'a str,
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

    fn holds(&self, member: &Member) -> bool {
        let searched = self.query.to_lowercase();
        let says = [
            Some(&member.name()),
            member.username.as_ref(),
            member.user_tag.as_ref(),
            Some(&member.user_id),
            Some(&member.grade),
        ]
        .into_iter()
        .flatten()
        .any(|written| written.to_lowercase().contains(&searched));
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
    filters: Vec<Filter>,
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

#[derive(Serialize)]
struct PoleRow {
    id: String,
    name: String,
    look: Option<PoleLook>,
    /// How far it is moved to the right.
    indent: f64,
    is_off_staff: bool,
    /// Its members and those of the poles under it.
    count: usize,
    /// The same, each member being in one pole.
    own_count: usize,
}

impl Directory {
    pub fn of(people: &People) -> Self {
        let view = people.view;
        let all: Vec<_> = people.staff.active().collect();
        let mut shown: Vec<_> = all
            .iter()
            .copied()
            .filter(|member| view.holds(member))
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
            is_shown.then(|| Filter {
                label: text(label),
                href: view.with(each, &[]),
                count: number(count as i64),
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

/// Who is in each pole, by their place in the list.
struct Tree<'a> {
    organisation: &'a Organisation,
    members: HashMap<&'a str, Vec<usize>>,
    /// The only pole of each one, when they are shown once.
    own: Vec<&'a str>,
    seen: HashSet<&'a str>,
    rows: Vec<Row>,
}

impl<'a> Tree<'a> {
    fn of(organisation: &'a Organisation, shown: &[&'a Member]) -> Self {
        let mut tree = Self {
            organisation,
            members: HashMap::new(),
            own: Vec::new(),
            seen: HashSet::new(),
            rows: Vec::new(),
        };
        for (at, member) in shown.iter().enumerate() {
            let theirs = organisation.poles_of(member);
            // In the order of the poles.
            let known: Vec<_> = organisation
                .poles
                .iter()
                .map(|pole| pole.id.as_str())
                .filter(|pole| theirs.contains(pole))
                .collect();
            let main = organisation.main_pole(member);
            let own = main
                .filter(|main| known.contains(main))
                .or_else(|| known.first().copied());
            tree.own.push(own.unwrap_or(NO_POLE));
            if known.is_empty() {
                tree.members.entry(NO_POLE).or_default().push(at);
            }
            for pole in known {
                tree.members.entry(pole).or_default().push(at);
            }
        }
        tree
    }

    fn rows(mut self) -> Vec<Row> {
        let organisation = self.organisation;
        let (roots, others): (Vec<_>, Vec<_>) = organisation.poles.iter().partition(|pole| {
            let parent = pole.parent_hierarchy_id.as_deref();
            parent.is_none_or(|parent| organisation.pole(parent).is_none())
        });
        // The others are reached from their root; those that turn in circles
        // have none.
        for pole in roots.into_iter().chain(others) {
            self.walk(pole, &[]);
        }
        let alone = self.members.get(NO_POLE).map_or(0, Vec::len);
        if alone > 0 {
            self.rows.push(Row {
                pole: Some(PoleRow {
                    id: NO_POLE.to_string(),
                    name: text("sx_no_pole"),
                    look: None,
                    indent: indent(0),
                    is_off_staff: false,
                    count: alone,
                    own_count: alone,
                }),
                ..Row::default()
            });
            self.list(NO_POLE, &[]);
        }
        self.rows
    }

    fn walk(&mut self, pole: &'a Pole, around: &[&'a str]) {
        if !self.seen.insert(&pole.id) {
            return;
        }
        let mut people = HashSet::new();
        self.gather(&pole.id, &mut people, &mut HashSet::new());
        if !people.is_empty() {
            let own: HashSet<_> = people.iter().filter(|(_, is_own)| *is_own).collect();
            let everyone: HashSet<_> = people.iter().map(|(at, _)| at).collect();
            self.rows.push(Row {
                under: around.join(" "),
                pole: Some(PoleRow {
                    id: pole.id.clone(),
                    name: pole.name.clone(),
                    look: Some(pole.look()),
                    indent: indent(around.len()),
                    is_off_staff: pole.is_off_staff(),
                    count: everyone.len(),
                    own_count: own.len(),
                }),
                ..Row::default()
            });
            self.list(&pole.id, around);
        }
        let around = [around, &[pole.id.as_str()]].concat();
        for child in children(self.organisation, &pole.id) {
            self.walk(child, &around);
        }
    }

    fn list(&mut self, pole: &str, around: &[&str]) {
        let under = [around, &[pole]].concat().join(" ");
        for at in self.members.get(pole).into_iter().flatten() {
            self.rows.push(Row {
                under: under.clone(),
                pole: None,
                person: *at,
                is_again: self.own[*at] != pole,
            });
        }
    }

    /// The members of `pole` and of those under it, with whether it is the pole
    /// they are shown in once.
    fn gather(
        &self,
        pole: &'a str,
        people: &mut HashSet<(usize, bool)>,
        seen: &mut HashSet<&'a str>,
    ) {
        if !seen.insert(pole) {
            return;
        }
        let own = self.members.get(pole).into_iter().flatten();
        people.extend(own.map(|at| (*at, self.own[*at] == pole)));
        for child in children(self.organisation, pole) {
            self.gather(&child.id, people, seen);
        }
    }
}

fn children<'a>(organisation: &'a Organisation, pole: &str) -> impl Iterator<Item = &'a Pole> {
    let poles = organisation.poles.iter();
    poles.filter(move |each| each.parent_hierarchy_id.as_deref() == Some(pole))
}

/// In `rem`.
fn indent(depth: usize) -> f64 {
    depth as f64 * 1.25
}
