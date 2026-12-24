//! The poles under one another, with their members.
use std::collections::{HashMap, HashSet};

use runique::prelude::*;

use super::{NO_POLE, Row};
use crate::staff_management::{
    answer::Member,
    grades_and_poles::organisation::{Organisation, Pole, PoleLook},
};
use pages_core::dashboard::shared::writing::translated_texts::text;

#[derive(Serialize)]
pub(super) struct PoleRow {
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

/// Who is in each pole, by their place in the list.
pub(super) struct Tree<'a> {
    pub(super) organisation: &'a Organisation,
    members: HashMap<&'a str, Vec<usize>>,
    /// The only pole of each one, when they are shown once.
    own: Vec<&'a str>,
    seen: HashSet<&'a str>,
    rows: Vec<Row>,
}

impl<'a> Tree<'a> {
    pub(super) fn of(organisation: &'a Organisation, shown: &[&'a Member]) -> Self {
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

    pub(super) fn rows(mut self) -> Vec<Row> {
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
