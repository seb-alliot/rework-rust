//! Who and which grades the forms offer.
use std::borrow::Cow;

use runique::prelude::*;

use super::answer;

/// A choice of a select: `value` and `label`.
#[derive(Serialize)]
pub struct Choice<'a> {
    pub(super) value: &'a str,
    pub(super) label: Cow<'a, str>,
}

impl<'a> Choice<'a> {
    pub(super) fn of(value: &'a str, label: impl Into<Cow<'a, str>>) -> Self {
        Self {
            value,
            label: label.into(),
        }
    }
}

/// The hierarchies, then the grades with the hierarchy they belong to, which
/// `dependent_fields.js` hides when another one is picked.
#[derive(Serialize)]
pub struct Targets<'a> {
    pub(super) hierarchies: Vec<Choice<'a>>,
    grades: Vec<GradeChoice<'a>>,
}

#[derive(Serialize)]
pub struct GradeChoice<'a> {
    pub(super) name: &'a str,
    /// Empty when it is in every hierarchy.
    hierarchy: &'a str,
}

impl<'a> Targets<'a> {
    pub(super) fn of(candidates: &'a answer::Candidates) -> Self {
        Self {
            hierarchies: candidates
                .hierarchies
                .iter()
                .map(|each| Choice::of(&each.id, each.name.as_str()))
                .collect(),
            grades: candidates
                .grades
                .iter()
                .map(|grade| GradeChoice {
                    name: &grade.name,
                    hierarchy: grade.hierarchy_id.as_deref().unwrap_or_default(),
                })
                .collect(),
        }
    }
}
