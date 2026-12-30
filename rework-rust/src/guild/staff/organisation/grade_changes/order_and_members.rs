//! The order of the grades, and the members that follow.
use runique::prelude::{serde_json::json, *};
use runique::sea_orm::{Condition, DatabaseTransaction, TransactionTrait};

use super::{bad_request, not_found};
use crate::{enter, organisation::roles::RoleAnswer, record_write};
use base_database::{db::now, places::numbered};
use base_web::{
    request::JsonBody,
    response::{Failure, refused_by_rule},
};
use base_writing::format::strings_in;
use entities_team::{
    staff_member_hierarchy_grade as pole_grade,
    staff_role::{ActiveModel, Column, Entity},
};
use guild_core::{access::InGuild, network::data_server_of};
use sea_query::Func;

/// `PATCH /staff/roles/order`: `{ orderedRoleIds }`. The grades it leaves out
/// follow the others.
pub async fn reorder(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;

    let Some(asked) = sent.get("orderedRoleIds").filter(|sent| sent.is_array()) else {
        return Err(bad_request("api.staff_grades_order_invalid"));
    };
    let grades: Vec<(String, i32)> = search!(Entity => GuildId eq data_id, Enabled eq true)
        .into_select()
        .select_only()
        .columns([Column::Id, Column::SortOrder])
        .into_tuple()
        .all(db)
        .await?;
    let places: HashMap<&str, i32> = grades
        .iter()
        .map(|(id, place)| (id.as_str(), *place))
        .collect();
    let mut seen = HashSet::new();
    let ordered: Vec<&str> = strings_in(asked)
        .filter(|id| places.contains_key(id))
        .chain(grades.iter().map(|(id, _)| id.as_str()))
        .filter(|id| seen.insert(*id))
        .collect();

    let transaction = db.begin().await?;
    // A grade already in its place isn't written again.
    let moved: Vec<(&str, i32)> = ordered
        .into_iter()
        .zip(0..)
        .filter(|(id, place)| places.get(id) != Some(place))
        .collect();
    numbered::<Entity>(
        Column::Id,
        Column::SortOrder,
        Some(Column::UpdatedAt),
        &moved,
    )
    .exec(&transaction)
    .await?;
    transaction.commit().await?;

    let count = asked.as_array().map_or(0, Vec::len);
    let details = format!("Ordre mis à jour pour {count} rôle(s)");
    record_write(&engine, &member, "Réorganisation rôles staff", &details).await;
    Ok(Json(json!({ "success": true })).into_response())
}

pub(super) async fn update(
    engine: &AEngine,
    member: &InGuild,
    data_id: &str,
    role_id: String,
    mut changes: ActiveModel,
) -> Result<Response, Failure> {
    let transaction = engine.db.begin().await?;
    // Held: the members to move are those of the pole it leaves.
    let (name_before, pole_before) = search!(Entity => Id eq role_id.as_str(), GuildId eq data_id)
        .into_select()
        .select_only()
        .columns([Column::Name, Column::HierarchyId])
        .lock_exclusive()
        .into_tuple::<(String, Option<String>)>()
        .one(&transaction)
        .await?
        .ok_or_else(not_found)?;

    changes.id = Set(role_id);
    let grade = changes
        .update(&transaction)
        .await
        .map_err(refused_by_rule)?;
    if let (Some(from), Some(to)) = (&pole_before, &grade.hierarchy_id)
        && from != to
    {
        move_members(&transaction, &name_before, from, to).await?;
    }
    transaction.commit().await?;

    let details = format!(
        "Rôle staff modifié: {} (Hiérarchie: {})",
        grade.name,
        grade.hierarchy_id.as_deref().unwrap_or("aucune")
    );
    record_write(engine, member, "Modification rôle staff", &details).await;
    Ok(Json(RoleAnswer::of(&grade)).into_response())
}

/// Moves who holds the grade named `grade` in the pole `from` to the pole `to`. Someone already
/// in it keeps the grade they have there.
async fn move_members(
    transaction: &DatabaseTransaction,
    grade: &str,
    from: &str,
    to: &str,
) -> Result<(), DbErr> {
    use pole_grade::Column;

    let same_name = {
        use sea_query::ExprTrait;
        Expr::from(Func::lower(Expr::col(Column::Grade))).eq(grade.to_lowercase())
    };
    let holders = Condition::all()
        .add(Column::HierarchyId.eq(from))
        .add(same_name);
    let moving = pole_grade::Entity::find()
        .select_only()
        .columns([Column::StaffMemberId, Column::Grade])
        .filter(holders.clone())
        .into_tuple::<(String, String)>()
        .all(transaction)
        .await?;
    if moving.is_empty() {
        return Ok(());
    }
    let moved = moving
        .into_iter()
        .map(|(staff_member_id, grade)| pole_grade::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            staff_member_id: Set(staff_member_id),
            hierarchy_id: Set(to.to_string()),
            grade: Set(grade),
            joined_at: Set(now()),
            created_at: Set(now()),
            updated_at: Set(now()),
        });
    pole_grade::Entity::insert_many(moved)
        .on_conflict_do_nothing_on([Column::StaffMemberId, Column::HierarchyId])
        .exec_without_returning(transaction)
        .await?;
    pole_grade::Entity::delete_many()
        .filter(holders)
        .exec(transaction)
        .await?;
    Ok(())
}
