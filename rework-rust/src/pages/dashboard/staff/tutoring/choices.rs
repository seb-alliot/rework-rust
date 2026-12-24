//! Who and which grades the forms offer.
use runique::prelude::*;

use super::answer;

/// A choice of a select: `value` and `label`.
#[derive(Serialize)]
pub struct Choice {
    pub(super) value: String,
    pub(super) label: String,
}

impl Choice {
    pub(super) fn of(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// The hierarchies, then the grades with the hierarchy they belong to, which
/// `dependent_fields.js` hides when another one is picked.
#[derive(Serialize)]
pub struct Targets {
    pub(super) hierarchies: Vec<Choice>,
    grades: Vec<GradeChoice>,
}

#[derive(Serialize)]
pub struct GradeChoice {
    pub(super) name: String,
    /// Empty when it is in every hierarchy.
    hierarchy: String,
}

impl Targets {
    pub(super) fn of(candidates: &answer::Candidates) -> Self {
        Self {
            hierarchies: candidates
                .hierarchies
                .iter()
                .map(|each| Choice::of(&each.id, &each.name))
                .collect(),
            grades: candidates
                .grades
                .iter()
                .map(|grade| GradeChoice {
                    name: grade.name.clone(),
                    hierarchy: grade.hierarchy_id.clone().unwrap_or_default(),
                })
                .collect(),
        }
    }
}
