//! Writing the grades the Discord roles give, and keeping them for the yearly
//! review.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::TryInsertResult;
use sea_query::CaseStatement;

use base_database::db::now;
use entities_team::staff_member_hierarchy_grade as pole_grade;
use entities_wrapped_recaps::staff_grade_change as change;

/// The grade a member takes in a pole.
pub(super) struct Change<'a> {
    pub(super) line: &'a str,
    pub(super) user_id: &'a str,
    pub(super) pole_id: &'a str,
    pub(super) grade: &'a str,
    /// Their line in the pole and the grade they had there.
    pub(super) place: Option<(&'a str, &'a str)>,
}

/// A line of the staff, and the pole it takes a grade in.
pub(super) type Written = (String, String);

fn place_of(row: pole_grade::Model) -> Written {
    (row.staff_member_id, row.hierarchy_id)
}

/// Gives their new grade to those already in the pole, all in one write.
pub(super) async fn move_up(db: &ADb, moves: &[&Change<'_>]) -> Result<Vec<Written>, DbErr> {
    use pole_grade::{Column, Entity};
    let places = || {
        moves
            .iter()
            .filter_map(|change| Some((change.place?.0, change.grade)))
    };
    if moves.is_empty() {
        return Ok(Vec::new());
    }
    let grades = places().fold(CaseStatement::new(), |grades, (id, grade)| {
        grades.case(Column::Id.eq(id), Expr::value(grade))
    });
    let rows = Entity::update_many()
        .col_expr(Column::Grade, grades.into())
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.is_in(places().map(|(id, _)| id)))
        .exec_with_returning(db)
        .await?;
    Ok(rows.into_iter().map(place_of).collect())
}

/// Puts the others in the pole, all in one write. Those the bot wrote first are
/// left out of the answer.
pub(super) async fn bring_in(db: &ADb, arrivals: &[&Change<'_>]) -> Result<Vec<Written>, DbErr> {
    use pole_grade::{ActiveModel, Column, Entity};
    if arrivals.is_empty() {
        return Ok(Vec::new());
    }
    let rows = arrivals.iter().map(|change| ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        staff_member_id: Set(change.line.to_string()),
        hierarchy_id: Set(change.pole_id.to_string()),
        grade: Set(change.grade.to_string()),
        joined_at: Set(now()),
        created_at: Set(now()),
        updated_at: Set(now()),
    });
    let inserted = Entity::insert_many(rows)
        .on_conflict_do_nothing_on([Column::StaffMemberId, Column::HierarchyId])
        .exec_with_returning_many(db)
        .await?;
    Ok(match inserted {
        TryInsertResult::Inserted(rows) => rows.into_iter().map(place_of).collect(),
        TryInsertResult::Empty | TryInsertResult::Conflicted => Vec::new(),
    })
}

/// Kept for the yearly review; the grades are written with or without it.
pub(super) async fn record<'a>(
    db: &ADb,
    data_id: &str,
    written: impl Iterator<Item = &'a Change<'a>>,
) {
    let rows: Vec<_> = written
        .map(|written| change::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(data_id.to_string()),
            user_id: Set(written.user_id.to_string()),
            hierarchy_id: Set(Some(written.pole_id.to_string())),
            from_grade: Set(written.place.map(|(_, grade)| grade.to_string())),
            to_grade: Set(Some(written.grade.to_string())),
            date_key: Set(Utc::now().format("%Y-%m-%d").to_string()),
            changed_at: Set(now()),
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    let recorded = change::Entity::insert_many(rows)
        .exec_without_returning(db)
        .await;
    if let Err(error) = recorded {
        tracing::warn!(%error, "changements de grade non journalisés");
    }
}
