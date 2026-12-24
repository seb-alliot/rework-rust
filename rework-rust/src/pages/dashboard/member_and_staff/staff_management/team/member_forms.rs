//! The dialogs that add a member to the staff, and to its poles.
use runique::prelude::*;

use super::person::{HeldGrade, People};
use crate::staff_management::{answer::Member, grades_and_poles::organisation::Organisation};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// A grade the script finds by its pole, or by the Discord role of the member.
#[derive(Serialize)]
struct GradeOption {
    name: String,
    pole: String,
    role: String,
    is_picked: bool,
}

/// As `components/staff/member_forms.html` takes it.
#[derive(Serialize)]
pub struct AddForm {
    grades: Vec<GradeOption>,
    poles: Vec<PoleGrades>,
}

#[derive(Serialize)]
struct PoleGrades {
    id: String,
    name: String,
    grades: Vec<String>,
}

impl AddForm {
    pub fn of(organisation: &Organisation) -> Self {
        let lowest = organisation.grades.len().saturating_sub(1);
        Self {
            grades: options(organisation, |at, _| at == lowest),
            poles: organisation
                .poles
                .iter()
                .map(|pole| PoleGrades {
                    id: pole.id.clone(),
                    name: pole.name.clone(),
                    grades: organisation
                        .grades_of(Some(&pole.id))
                        .map(|grade| grade.name.clone())
                        .collect(),
                })
                .filter(|pole| !pole.grades.is_empty())
                .collect(),
        }
    }
}

/// The poles of a member.
#[derive(Serialize)]
pub struct PolesForm {
    member_id: String,
    title: String,
    current: Vec<HeldGrade>,
    deletes: bool,
    poles: Vec<PoleOption>,
    grades: Vec<GradeOption>,
    closes_to: String,
}

#[derive(Serialize)]
struct PoleOption {
    id: String,
    label: String,
    /// The grade picked with it: theirs, or the highest.
    grade: String,
    is_picked: bool,
}

impl PolesForm {
    pub fn of(people: &People, member: &Member, closes_to: String) -> Self {
        let organisation = people.organisation;
        let usual = organisation.usual_grade(member);
        Self {
            member_id: member.user_id.clone(),
            title: text_with(
                "sm_modal_member_hierarchies_title",
                &[("name", &member.name())],
            ),
            current: people.poles_of(member),
            deletes: people.staff.rights.deletes_directory,
            poles: organisation
                .poles
                .iter()
                .map(|pole| {
                    let mut own = member.hierarchy_grades.iter();
                    let held = own.find(|held| held.hierarchy_id == pole.id);
                    let highest = organisation.grades_of(Some(&pole.id)).next();
                    PoleOption {
                        id: pole.id.clone(),
                        label: match held {
                            Some(_) => format!("{}{}", pole.name, text("sm_already_linked_suffix")),
                            None => pole.name.clone(),
                        },
                        grade: held
                            .map(|held| &held.grade)
                            .or_else(|| highest.map(|grade| &grade.name))
                            .cloned()
                            .unwrap_or_default(),
                        is_picked: usual.is_some_and(|(usual, _)| usual == pole.id),
                    }
                })
                .collect(),
            grades: options(organisation, |_, grade| {
                usual.is_some_and(|(_, usual)| usual == grade)
            }),
            closes_to,
        }
    }
}

fn options(
    organisation: &Organisation,
    is_picked: impl Fn(usize, &str) -> bool,
) -> Vec<GradeOption> {
    let grades = organisation.grades.iter().enumerate();
    grades
        .map(|(at, grade)| GradeOption {
            is_picked: is_picked(at, &grade.name),
            name: grade.name.clone(),
            pole: grade.hierarchy_id.clone().unwrap_or_default(),
            role: grade.discord_role_id.clone().unwrap_or_default(),
        })
        .collect()
}
