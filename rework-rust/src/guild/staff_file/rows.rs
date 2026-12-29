//! Writing the line of a member of the staff, and their grade in a pole.
// Bot: staffRowUpsert.ts. An old database may miss the unique indexes of these two
// tables: they are read, then written, and the second of two writes at once changes
// the line of the first.
use runique::sea_orm::{ActiveValue, Condition, SqlErr};
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    Team,
    grade_history::{GradeChange, record},
};
use entities_team::{staff_member, staff_member_hierarchy_grade as pole_grade};

/// The line of the staff `named` points at, by its own identifier or by the
/// Discord account of the member; the oldest one where an old database kept
/// two. `None` for someone who isn't in the staff.
pub async fn line_named(db: &ADb, data_id: &str, named: &str) -> Result<Option<String>, DbErr> {
    let pointed_at = Condition::any()
        .add(staff_member::Column::Id.eq(named))
        .add(staff_member::Column::UserId.eq(named));
    staff_member::Entity::find()
        .select_only()
        .column(staff_member::Column::Id)
        .filter(staff_member::Column::GuildId.eq(data_id))
        .filter(pointed_at)
        .order_by_asc(staff_member::Column::CreatedAt)
        .into_tuple::<String>()
        .one(db)
        .await
}

fn is_already_there(error: &DbErr) -> bool {
    matches!(error.sql_err(), Some(SqlErr::UniqueConstraintViolation(_)))
}

/// Puts the member `user_id` in the staff, or writes `line` on the place they have.
/// `line` holds neither the identifiers nor the server.
pub(crate) async fn write_line(
    team: &Team,
    user_id: &str,
    line: staff_member::ActiveModel,
) -> Result<staff_member::Model, DbErr> {
    if let Some(found) = current_line(team, user_id).await? {
        return change_line(team, user_id, found, line).await;
    }
    let mut arriving = line.clone();
    arriving.guild_id = Set(team.data_id.clone());
    arriving.user_id = Set(user_id.to_string());
    let written = match arriving.insert(team.db()).await {
        Ok(written) => written,
        Err(error) if is_already_there(&error) => {
            let found = current_line(team, user_id).await?.ok_or(error)?;
            return change_line(team, user_id, found, line).await;
        }
        Err(error) => return Err(error),
    };
    let arrival = GradeChange {
        user_id,
        from: None,
        to: Some(&written.grade),
        pole_id: None,
    };
    record(team, arrival).await;
    Ok(written)
}

/// The line of a member and their grade.
async fn current_line(team: &Team, user_id: &str) -> Result<Option<(String, String)>, DbErr> {
    search!(staff_member::Entity =>
        GuildId eq team.data_id.as_str(), UserId eq user_id, asc CreatedAt)
    .into_select()
    .select_only()
    .columns([staff_member::Column::Id, staff_member::Column::Grade])
    .into_tuple()
    .one(team.db())
    .await
}

async fn change_line(
    team: &Team,
    user_id: &str,
    (id, grade): (String, String),
    mut line: staff_member::ActiveModel,
) -> Result<staff_member::Model, DbErr> {
    let changes_grade = matches!(line.grade, ActiveValue::Set(_));
    line.id = Set(id);
    let written = line.update(team.db()).await?;
    if changes_grade {
        let change = GradeChange {
            user_id,
            from: Some(&grade),
            to: Some(&written.grade),
            pole_id: None,
        };
        record(team, change).await;
    }
    Ok(written)
}

/// Gives the line `line` of the staff, the member `user_id`, the grade `grade` in a
/// pole, whether they were in it or not.
pub async fn write_pole_grade(
    team: &Team,
    (line, user_id): (&str, &str),
    pole_id: &str,
    grade: &str,
) -> Result<pole_grade::Model, DbErr> {
    let change = |from| GradeChange {
        user_id,
        from,
        to: Some(grade),
        pole_id: Some(pole_id),
    };
    let before = match current_place(team, line, pole_id).await? {
        Some(before) => before,
        None => {
            let arriving = pole_grade::ActiveModel {
                staff_member_id: Set(line.to_string()),
                hierarchy_id: Set(pole_id.to_string()),
                grade: Set(grade.to_string()),
                ..Default::default()
            };
            match arriving.insert(team.db()).await {
                Ok(written) => {
                    record(team, change(None)).await;
                    return Ok(written);
                }
                Err(error) if is_already_there(&error) => {
                    current_place(team, line, pole_id).await?.ok_or(error)?
                }
                Err(error) => return Err(error),
            }
        }
    };
    let changed = pole_grade::ActiveModel {
        id: Set(before.id),
        grade: Set(grade.to_string()),
        ..Default::default()
    };
    let written = changed.update(team.db()).await?;
    record(team, change(Some(before.grade.as_str()))).await;
    Ok(written)
}

async fn current_place(
    team: &Team,
    line: &str,
    pole_id: &str,
) -> Result<Option<pole_grade::Model>, DbErr> {
    search!(pole_grade::Entity => StaffMemberId eq line, HierarchyId eq pole_id)
        .first(team.db())
        .await
}
