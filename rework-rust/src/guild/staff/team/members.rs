//! `/staff/members`: the whole staff, each with their active warnings,
//! their blacklist, their ongoing trial periods and their grade in each pole.
//!
//! The pages of the absences and of the planning only ask whether someone is
//! blacklisted or on trial: without the section, that much stays and the
//! reason goes.
//!
//! Adding someone, changing their grade and suspending them stay with the bot:
//! they give and take Discord roles.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::member_sheet::shown_warning;
use crate::{
    DIRECTORY, enter,
    organisation::{grades_from_discord, poles},
    record_write, refused,
};
use base::common::{web::response::Failure, writing::format::iso_date};
use entities_team::{
    staff_blacklist as blacklist, staff_hierarchy as pole, staff_member,
    staff_member_hierarchy_grade as pole_grade, staff_warning as warning, testing_period as period,
    testing_period::TestingPeriodStatus,
};
use guild_core::{
    access::InGuild, features::sections::Sections, network::data_server, staff_rows as rows,
};
use guild_tutoring::trial_periods::shown_period;

const DISCIPLINE: &str = "discipline";
const TUTORING: &str = "tutoring";

#[derive(Serialize)]
pub struct MembersAnswer {
    pub members: Vec<Value>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let open = Sections::of(db, &member, DIRECTORY).await?;
    let sees = |section: &str| member.access.can_manage_settings() || open.rights(section).can_view;
    let (sees_discipline, sees_tutoring) = (sees(DISCIPLINE), sees(TUTORING));
    let data_id = data_server(db, &member.guild_id).await;
    grades_from_discord::follow(&engine, &member.guild_id, &data_id).await;

    let staff = staff_member::Entity::find()
        .filter(staff_member::Column::GuildId.eq(data_id.as_str()))
        .order_by_asc(staff_member::Column::Grade)
        .order_by_asc(staff_member::Column::CreatedAt)
        .all(db)
        .await?;
    if staff.is_empty() {
        return Ok(Json(json!({ "members": [] })).into_response());
    }
    let lines: Vec<&str> = staff.iter().map(|member| member.id.as_str()).collect();
    let warnings = async {
        if !sees_discipline {
            return Ok(Vec::new());
        }
        warning::Entity::find()
            .filter(warning::Column::StaffUserId.is_in(lines.iter().copied()))
            .filter(warning::Column::IsActive.eq(true))
            .all(db)
            .await
    };
    let blacklisted = blacklist::Entity::find()
        .filter(blacklist::Column::StaffUserId.is_in(lines.iter().copied()))
        .filter(blacklist::Column::IsActive.eq(true))
        .all(db);
    let periods = period::Entity::find()
        .filter(period::Column::StaffUserId.is_in(lines.iter().copied()))
        .filter(period::Column::Status.eq(TestingPeriodStatus::Ongoing))
        .all(db);
    let grades = pole_grade::Entity::find()
        .filter(pole_grade::Column::StaffMemberId.is_in(lines.iter().copied()))
        .order_by_asc(pole_grade::Column::CreatedAt)
        .all(db);
    let (warnings, blacklisted, periods, grades) =
        tokio::try_join!(warnings, blacklisted, periods, grades)?;

    // Each pole is read once, however many members it has.
    let pole_ids: HashSet<&str> = grades
        .iter()
        .map(|grade| grade.hierarchy_id.as_str())
        .collect();
    let known_poles = if pole_ids.is_empty() {
        Vec::new()
    } else {
        pole::Entity::find()
            .filter(pole::Column::Id.is_in(pole_ids))
            .all(db)
            .await?
    };
    let known_poles: HashMap<&str, _> = known_poles
        .iter()
        .map(|pole| (pole.id.as_str(), poles::pole_as_json(pole)))
        .collect();

    let members: Vec<_> = staff
        .iter()
        .map(|member| {
            let line = &member.id;
            let mut shown = rows::staff_member(member);
            shown["warnings"] = warnings
                .iter()
                .filter(|warning| warning.staff_user_id == *line)
                .map(shown_warning)
                .collect();
            shown["blacklistEntries"] = blacklisted
                .iter()
                .filter(|entry| entry.staff_user_id == *line)
                .map(|entry| shown_entry(entry, sees_discipline))
                .collect();
            shown["testingPeriods"] = periods
                .iter()
                .filter(|period| period.staff_user_id == *line)
                .map(|period| {
                    if sees_tutoring {
                        shown_period(period)
                    } else {
                        json!({ "id": period.id, "status": period.status.db_value() })
                    }
                })
                .collect();
            shown["hierarchyGrades"] = grades
                .iter()
                .filter(|grade| grade.staff_member_id == *line)
                .map(|grade| {
                    json!({
                        "id": grade.id,
                        "staffMemberId": grade.staff_member_id,
                        "hierarchyId": grade.hierarchy_id,
                        "grade": grade.grade,
                        "joinedAt": iso_date(&grade.joined_at),
                        "createdAt": iso_date(&grade.created_at),
                        "updatedAt": iso_date(&grade.updated_at),
                        "hierarchy": known_poles.get(grade.hierarchy_id.as_str()),
                    })
                })
                .collect();
            shown
        })
        .collect();
    Ok(Json(MembersAnswer { members }).into_response())
}

fn shown_entry(entry: &blacklist::Model, in_full: bool) -> Value {
    if !in_full {
        return json!({ "id": entry.id, "isActive": entry.is_active });
    }
    json!({
        "id": entry.id,
        "guildId": entry.guild_id,
        "staffUserId": entry.staff_user_id,
        "issuedByUserId": entry.issued_by_user_id,
        "reason": entry.reason,
        "startDate": iso_date(&entry.start_date),
        "endDate": entry.end_date.as_ref().map(iso_date),
        "isActive": entry.is_active,
        "notes": entry.notes,
        "createdAt": iso_date(&entry.created_at),
        "updatedAt": iso_date(&entry.updated_at),
    })
}

#[derive(Deserialize)]
pub struct AccountInPath {
    user_id: String,
}

#[derive(Serialize)]
pub struct MemberAnswer {
    pub member: Value,
}

/// `POST /staff/members/{user_id}/tutor`: makes the member a tutor, or no
/// longer one.
pub async fn switch_tutor(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(AccountInPath { user_id }): Path<AccountInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let Some(staff) = staff_member::Entity::find()
        .filter(staff_member::Column::GuildId.eq(data_id))
        .filter(staff_member::Column::UserId.eq(user_id.as_str()))
        .one(db)
        .await?
    else {
        return Err(refused(StatusCode::NOT_FOUND, "api.staff_member_not_found"));
    };
    let staff = staff_member::ActiveModel {
        is_tutor: Set(!staff.is_tutor),
        id: Set(staff.id),
        ..Default::default()
    }
    .update(db)
    .await?;

    let (action, state) = if staff.is_tutor {
        ("Activation tuteur", "ON")
    } else {
        ("Désactivation tuteur", "OFF")
    };
    let details = format!("Statut tuteur modifié pour {user_id}: {state}");
    record_write(&engine, &member, action, &details).await;
    Ok(Json(MemberAnswer {
        member: rows::staff_member(&staff),
    })
    .into_response())
}
