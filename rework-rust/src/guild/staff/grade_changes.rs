//! `/staff/roles`: adding, changing, ordering and removing the grades of the
//! staff. Nothing here touches the Discord role a grade stands for.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{ActiveValue, Condition, DatabaseTransaction, TransactionTrait};
use sea_query::Func;

use super::{clearance_levels, enter, refused, roles::shown, written};
use crate::{
    common::{
        db::now,
        format::strings_in,
        request::JsonBody,
        response::{Failure, refused_by_rule},
    },
    entities::{
        staff_hierarchy as pole, staff_member_hierarchy_grade as pole_grade,
        staff_role::{ActiveModel, Column, Entity, Model},
    },
    guild::{access::InGuild, network::data_server},
};

#[derive(Deserialize)]
pub struct GradeInPath {
    role_id: String,
}

fn wrong(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}

fn not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.staff_grade_not_found")
}

fn whole(sent: &Value) -> Option<i32> {
    let number = sent.as_f64().filter(|number| number.fract() == 0.0)?;
    i32::try_from(number as i64).ok()
}

/// What a write sends of a grade. A field left out stays as it is.
struct Sent<'a>(&'a Value);

impl Sent<'_> {
    fn name(&self) -> Result<ActiveValue<String>, Failure> {
        match self.0.get("name") {
            None => Ok(NotSet),
            Some(Value::String(name)) if !name.is_empty() => Ok(Set(name.clone())),
            Some(_) => Err(wrong("api.payload_invalid")),
        }
    }

    /// A text, or `null` for none; an empty one is none too.
    fn text(&self, name: &str) -> Result<ActiveValue<Option<String>>, Failure> {
        match self.0.get(name) {
            None => Ok(NotSet),
            Some(Value::Null) => Ok(Set(None)),
            Some(Value::String(text)) => {
                Ok(Set(Some(text.clone()).filter(|text| !text.is_empty())))
            }
            Some(_) => Err(wrong("api.payload_invalid")),
        }
    }

    fn number(&self, name: &str) -> Result<ActiveValue<i32>, Failure> {
        let sent = self.0.get(name);
        sent.map_or(Ok(NotSet), |sent| {
            let number = whole(sent).ok_or_else(|| wrong("api.payload_invalid"))?;
            Ok(Set(number))
        })
    }

    fn switch(&self, name: &str) -> Result<ActiveValue<bool>, Failure> {
        match self.0.get(name) {
            None => Ok(NotSet),
            Some(Value::Bool(on)) => Ok(Set(*on)),
            Some(_) => Err(wrong("api.payload_invalid")),
        }
    }

    /// The pole of the grade, one of the server.
    async fn pole(&self, db: &ADb, data_id: &str) -> Result<ActiveValue<Option<String>>, Failure> {
        let sent = self.text("hierarchyId")?;
        if let Set(Some(id)) = &sent {
            let known = pole::Entity::find_by_id(id.as_str())
                .filter(pole::Column::GuildId.eq(data_id))
                .count(db)
                .await?;
            if known == 0 {
                return Err(wrong("api.custom_form_pole_not_found"));
            }
        }
        Ok(sent)
    }

    async fn clearance(
        &self,
        db: &ADb,
        data_id: &str,
    ) -> Result<ActiveValue<Option<String>>, Failure> {
        match self.0.get("clearanceLevelId") {
            Some(sent) => Ok(Set(clearance_levels::to_give(db, data_id, sent).await?)),
            None => Ok(NotSet),
        }
    }
}

/// `POST /staff/roles`: `{ name, level, discordRoleId?, color?, hierarchyId?,
/// isResponsable?, clearanceLevelId? }`. The grade goes after all the others.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let name = sent.get("name").and_then(Value::as_str);
    let name = name.filter(|name| !name.is_empty());
    let (Some(name), Some(level)) = (name, sent.get("level").and_then(whole)) else {
        return Err(wrong("api.staff_grade_incomplete"));
    };
    let sent = Sent(&sent);
    let last = Entity::find()
        .select_only()
        .column_as(Column::SortOrder.max(), "last")
        .filter(Column::GuildId.eq(data_id.as_str()))
        .into_tuple::<Option<i32>>()
        .one(db)
        .await?
        .flatten();
    let grade = ActiveModel {
        name: Set(name.to_string()),
        level: Set(level),
        discord_role_id: sent.text("discordRoleId")?,
        color: sent.text("color")?,
        sort_order: Set(last.unwrap_or(-1) + 1),
        hierarchy_id: sent.pole(db, &data_id).await?,
        is_responsable: sent.switch("isResponsable")?,
        clearance_level_id: sent.clearance(db, &data_id).await?,
        guild_id: Set(data_id),
        ..Default::default()
    }
    .insert(db)
    .await
    .map_err(refused_by_rule)?;

    let details = format!("Nouveau rôle staff: {}", grade.name);
    written(&engine, &member, "Création rôle staff", &details).await;
    let answer = Json(json!({ "role": shown(&grade) }));
    Ok((StatusCode::CREATED, answer).into_response())
}

/// `PATCH /staff/roles/order`: `{ orderedRoleIds }`. The grades it leaves out
/// follow the others.
pub async fn reorder(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let Some(asked) = sent.get("orderedRoleIds").filter(|sent| sent.is_array()) else {
        return Err(wrong("api.staff_grades_order_invalid"));
    };
    let grades: Vec<(String, i32)> = Entity::find()
        .select_only()
        .columns([Column::Id, Column::SortOrder])
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Enabled.eq(true))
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
    for (place, id) in (0..).zip(ordered) {
        // A grade already in its place isn't written again.
        if places.get(id) == Some(&place) {
            continue;
        }
        let moved = ActiveModel {
            id: Set(id.to_string()),
            sort_order: Set(place),
            ..Default::default()
        };
        moved.update(&transaction).await?;
    }
    transaction.commit().await?;

    let count = asked.as_array().map_or(0, Vec::len);
    let details = format!("Ordre mis à jour pour {count} rôle(s)");
    written(&engine, &member, "Réorganisation rôles staff", &details).await;
    Ok(Json(json!({ "success": true })).into_response())
}

/// `PATCH /staff/roles/{role_id}`: only what is sent changes. A grade that goes
/// to another pole takes its members along.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(GradeInPath { role_id }): Path<GradeInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let sent = Sent(&sent);
    let changes = ActiveModel {
        id: Set(role_id),
        name: sent.name()?,
        level: sent.number("level")?,
        discord_role_id: sent.text("discordRoleId")?,
        color: sent.text("color")?,
        hierarchy_id: sent.pole(db, &data_id).await?,
        is_responsable: sent.switch("isResponsable")?,
        sort_order: sent.number("sortOrder")?,
        clearance_level_id: sent.clearance(db, &data_id).await?,
        ..Default::default()
    };
    let before = Entity::find_by_id(changes.id.as_ref().as_str())
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?
        .ok_or_else(not_found)?;

    let transaction = db.begin().await?;
    let grade = changes
        .update(&transaction)
        .await
        .map_err(refused_by_rule)?;
    if let (Some(from), Some(to)) = (&before.hierarchy_id, &grade.hierarchy_id)
        && from != to
    {
        move_members(&transaction, &before, from, to).await?;
    }
    transaction.commit().await?;

    let details = format!(
        "Rôle staff modifié: {} (Hiérarchie: {})",
        grade.name,
        grade.hierarchy_id.as_deref().unwrap_or("aucune")
    );
    written(&engine, &member, "Modification rôle staff", &details).await;
    Ok(Json(json!({ "role": shown(&grade) })).into_response())
}

/// Moves who holds `grade` in the pole `from` to the pole `to`. Someone already
/// in it keeps the grade they have there.
async fn move_members(
    transaction: &DatabaseTransaction,
    grade: &Model,
    from: &str,
    to: &str,
) -> Result<(), DbErr> {
    use pole_grade::Column;

    let same_name = {
        use sea_query::ExprTrait;
        Expr::from(Func::lower(Expr::col(Column::Grade))).eq(grade.name.to_lowercase())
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

/// `DELETE /staff/roles/{role_id}`. The places of the others keep their gap: the
/// order is the same.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(GradeInPath { role_id }): Path<GradeInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let grade = Entity::find_by_id(role_id.as_str())
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    Entity::delete_by_id(role_id.as_str())
        .exec(db)
        .await
        .map_err(refused_by_rule)?;

    let details = format!("Rôle staff supprimé: {} ({role_id})", grade.name);
    written(&engine, &member, "Suppression rôle staff", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
