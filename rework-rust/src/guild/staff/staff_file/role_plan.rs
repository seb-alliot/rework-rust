//! The Discord roles a member of the staff should have, from what the server set up.
// Bot: staffGradeRoles.ts, `planStaffRoles`.
use runique::prelude::*;

use entities_team::{staff_hierarchy, staff_member_hierarchy_grade, staff_role};

/// A grade of the server that is in use.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "staff_role::Entity")]
pub(crate) struct Grade {
    pub(crate) name: String,
    pub(crate) hierarchy_id: Option<String>,
    pub(crate) discord_role_id: Option<String>,
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "staff_hierarchy::Entity")]
pub(crate) struct Pole {
    pub(crate) id: String,
    pub(crate) enabled: bool,
    pub(crate) pole_role_id: Option<String>,
    pub(crate) is_staff: bool,
}

/// The grade a member holds in a pole.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "staff_member_hierarchy_grade::Entity")]
pub(crate) struct Held {
    pub(crate) hierarchy_id: String,
    pub(crate) grade: String,
}

/// What a server set up for the roles of its staff.
pub(crate) struct StaffRoles {
    /// Of everyone in the staff.
    pub(crate) base: Option<String>,
    /// Of those on trial.
    pub(crate) trial: Option<String>,
    /// Of those who left.
    pub(crate) former: Option<String>,
    pub(crate) grades: Vec<Grade>,
    pub(crate) poles: Vec<Pole>,
}

/// What changes in the roles of a member, each role once.
pub(crate) struct RolePlan {
    pub(crate) given: Vec<String>,
    pub(crate) taken: Vec<String>,
}

fn is_trial_grade(name: &str) -> bool {
    let name = name.to_lowercase();
    name.contains("test") || name.contains("helper")
}

/// The roles for the grade `grade`, of the pole `pole_id` when it is known. A member
/// keeps the role of each grade they hold in the other poles.
pub(crate) fn planned(
    roles: &StaffRoles,
    grade: &str,
    pole_id: Option<&str>,
    held: &[Held],
) -> RolePlan {
    let wanted = grade.to_lowercase();
    let same_name: Vec<&Grade> = roles
        .grades
        .iter()
        .filter(|grade| grade.name.to_lowercase() == wanted)
        .collect();
    // Two poles with a grade of that name: the one asked for, never the first found.
    let target = same_name
        .iter()
        .find(|grade| pole_id.is_some() && grade.hierarchy_id.as_deref() == pole_id)
        .or(match same_name.as_slice() {
            [only] => Some(only),
            _ => None,
        })
        .copied();
    let target_pole = target.and_then(|grade| grade.hierarchy_id.as_deref());

    // The grade held in the pole of the target is replaced by it.
    let others: Vec<&Held> = held
        .iter()
        .filter(|held| Some(held.hierarchy_id.as_str()) != target_pole)
        .collect();
    let role_of = |held: &&Held| {
        let same = |grade: &&Grade| {
            grade.hierarchy_id.as_deref() == Some(held.hierarchy_id.as_str())
                && grade.name == held.grade
        };
        roles.grades.iter().find(same)?.discord_role_id.as_deref()
    };

    let is_outside = |pole_id: Option<&str>| {
        roles
            .poles
            .iter()
            .any(|pole| !pole.is_staff && Some(pole.id.as_str()) == pole_id)
    };
    // A pole outside the staff gives neither the role of the staff nor the trial's.
    let is_staff = !is_outside(target_pole)
        || held
            .iter()
            .any(|held| !is_outside(Some(held.hierarchy_id.as_str())));
    let on_trial = is_staff
        && (is_trial_grade(grade) || others.iter().any(|held| is_trial_grade(&held.grade)));

    let is_in = |pole: &&Pole| {
        pole_id == Some(pole.id.as_str()) || held.iter().any(|held| held.hierarchy_id == pole.id)
    };
    let of_poles = roles
        .poles
        .iter()
        .filter(|pole| pole.enabled)
        .filter(is_in)
        .filter_map(|pole| pole.pole_role_id.as_deref());
    let given = others
        .iter()
        .filter_map(role_of)
        .chain(target.and_then(|grade| grade.discord_role_id.as_deref()))
        .chain(roles.base.as_deref().filter(|_| is_staff))
        .chain(of_poles)
        .chain(roles.trial.as_deref().filter(|_| on_trial));
    let given = each_once(given);

    let taken = roles
        .of_grades_and_poles()
        .filter(|id| !given.iter().any(|given| given == id))
        .chain(roles.trial.as_deref().filter(|_| !on_trial))
        .chain(roles.base.as_deref().filter(|_| !is_staff))
        // Back in the staff: no longer a former member of it.
        .chain(roles.former.as_deref().filter(|_| is_staff));
    let taken = each_once(taken);
    RolePlan { given, taken }
}

/// Without the empty ones a form may have left.
fn each_once<'a>(ids: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut seen = HashSet::new();
    ids.filter(|id| !id.is_empty() && seen.insert(*id))
        .map(str::to_string)
        .collect()
}

impl StaffRoles {
    fn of_grades_and_poles(&self) -> impl Iterator<Item = &str> {
        let grades = self.grades.iter().map(|grade| &grade.discord_role_id);
        let poles = self.poles.iter().map(|pole| &pole.pole_role_id);
        grades.chain(poles).filter_map(Option::as_deref)
    }

    /// Everything the staff gave: what someone who leaves it loses.
    pub(crate) fn all_given(&self) -> Vec<String> {
        let own = [self.base.as_deref(), self.trial.as_deref()];
        each_once(own.into_iter().flatten().chain(self.of_grades_and_poles()))
    }

    /// Whether `role_ids` only come from poles outside the staff.
    pub(crate) fn are_all_outside(&self, role_ids: &[&str]) -> bool {
        let outside: HashSet<&str> = self
            .poles
            .iter()
            .filter(|pole| !pole.is_staff)
            .map(|pole| pole.id.as_str())
            .collect();
        let of_grade = |grade: &Grade, role_id: &str| {
            grade.discord_role_id.as_deref() == Some(role_id)
                && grade
                    .hierarchy_id
                    .as_deref()
                    .is_some_and(|pole_id| outside.contains(pole_id))
        };
        let of_pole = |pole: &Pole, role_id: &str| {
            !pole.is_staff && pole.pole_role_id.as_deref() == Some(role_id)
        };
        !role_ids.is_empty()
            && role_ids.iter().all(|id| {
                self.grades.iter().any(|grade| of_grade(grade, id))
                    || self.poles.iter().any(|pole| of_pole(pole, id))
            })
    }
}
