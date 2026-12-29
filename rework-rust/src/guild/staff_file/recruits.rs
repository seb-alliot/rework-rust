//! A candidate who enters the staff: their line, the grade of their pole, their trial and
//! the Discord roles that go with it.
// Bot: recruitmentService.ts, `hireCandidate`.
use runique::prelude::*;

use super::{
    Team,
    discord_roles::apply,
    people::Known,
    role_plan::{RolePlan, StaffRoles},
    rows::{write_line, write_pole_grade},
};
use base_database::db::set_if_present;
use entities_team::{staff_member, testing_period};

pub struct Recruit<'a> {
    pub user_id: &'a str,
    /// The grade they are taken with.
    pub grade: &'a str,
    /// The one their line shows: another for who is already in the staff.
    pub main_grade: &'a str,
    pub pole_id: Option<&'a str>,
    /// 0: no trial.
    pub trial_days: i32,
    /// The pole isn't part of the staff.
    pub is_outside: bool,
}

/// Writes the line of the newcomer, then gives them their roles: one Discord refuses is
/// only logged.
pub async fn recruit(team: &Team, new: Recruit<'_>) -> Result<staff_member::Model, DbErr> {
    let known = Known::default().completed(team, new.user_id).await;
    let line = staff_member::ActiveModel {
        grade: Set(new.main_grade.to_string()),
        user_tag: set_if_present(known.tag.map(Some)),
        username: set_if_present(known.username.map(Some)),
        display_name: set_if_present(known.display_name.map(Some)),
        avatar_url: set_if_present(known.avatar_url.map(Some)),
        ..Default::default()
    };
    let written = write_line(team, new.user_id, line).await?;
    if let Some(pole_id) = new.pole_id {
        let who = (written.id.as_str(), new.user_id);
        write_pole_grade(team, who, pole_id, new.grade).await?;
    }
    if new.trial_days > 0 {
        testing_period::ActiveModel {
            guild_id: Set(team.guild_id.clone()),
            staff_user_id: Set(written.id.clone()),
            planned_duration_days: Set(new.trial_days),
            target_grade: Set(Some(new.grade.to_string())),
            hierarchy_id: Set(new.pole_id.map(str::to_string)),
            ..Default::default()
        }
        .insert(team.db())
        .await?;
    }
    if let Some(roles) = StaffRoles::of(team).await?
        && let Err(error) = apply(team, new.user_id, roles_of(&roles, &new)).await
    {
        tracing::error!(%error, user_id = new.user_id, "rôles de la recrue non donnés");
    }
    Ok(written)
}

/// The roles of a recruit; those of the grades they already have stay.
fn roles_of(roles: &StaffRoles, new: &Recruit<'_>) -> RolePlan {
    let of_grade = roles
        .grades
        .iter()
        .find(|grade| grade.name == new.grade && grade.hierarchy_id.as_deref() == new.pole_id)
        .and_then(|grade| grade.discord_role_id.as_ref());
    let of_pole = roles
        .poles
        .iter()
        .find(|pole| pole.enabled && Some(pole.id.as_str()) == new.pole_id)
        .and_then(|pole| pole.pole_role_id.as_ref());
    let base = roles.base.as_ref().filter(|_| !new.is_outside);
    let is_on_trial = !new.is_outside && new.trial_days > 0;
    let trial = roles.trial.as_ref().filter(|_| is_on_trial);
    let former = roles.former.as_ref().filter(|_| !new.is_outside);

    let mut given: Vec<String> = Vec::new();
    for role_id in [of_grade, of_pole, base, trial].into_iter().flatten() {
        if !role_id.is_empty() && !given.contains(role_id) {
            given.push(role_id.clone());
        }
    }
    let taken = former.filter(|id| !id.is_empty() && !given.contains(id));
    RolePlan {
        taken: taken.into_iter().cloned().collect(),
        given,
    }
}
