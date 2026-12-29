//! `/staff/hierarchies`: adding, changing and removing the poles of the staff, with the
//! Discord role of each and the separators between them.
pub mod pole_members;
mod pole_roles;
mod sent_pole;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{
    poles::ShownPole,
    roles::ShownGrade,
    separators::{self, ShownSeparator},
};
use crate::{enter, record_write, refused};
use base_database::db::short_id;
use base_web::{
    request::JsonBody,
    response::{Failure, refused_by_rule},
};
use base_writing::sent_values::is_truthy;
use entities_team::{
    staff_hierarchy::{Column, Entity, Model},
    staff_member, staff_member_hierarchy_grade as pole_grade, staff_role as grade,
};
use guild_core::access::InGuild;
use guild_staff_file::Team;
use sent_pole::{bad_request, changes_in, parent_in};

#[derive(Deserialize)]
pub struct PoleInPath {
    pub pole_id: String,
}

#[derive(Serialize)]
struct WrittenPole<'a> {
    #[serde(flatten)]
    pole: ShownPole<'a>,
    roles: Vec<ShownGrade<'a>>,
}

/// A pole once written, and what came of the separators when they had to follow.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PoleAnswer<'a> {
    hierarchy: WrittenPole<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    separators: Option<Vec<ShownSeparator>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    separator_error: Option<String>,
}

type Separators = (Option<Vec<ShownSeparator>>, Option<String>);

/// The pole is written whatever Discord answers about the separators.
async fn follow_separators(engine: &AEngine, guild_id: &str) -> Separators {
    match separators::apply_on(engine, guild_id).await {
        Ok(separators) => (Some(separators), None),
        Err(Failure::Refused(_, said)) if said["error"].is_string() => {
            (None, said["error"].as_str().map(str::to_string))
        }
        Err(error) => {
            if let Failure::Db(error) = &error {
                tracing::error!(%error, "séparateurs non appliqués");
            }
            (None, Some(t("api.staff_separators_failed").into_owned()))
        }
    }
}

fn asks_for_role(sent: &Value) -> bool {
    sent.get("createPoleRole").is_some_and(is_truthy)
}

fn not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.staff_pole_not_found")
}

/// `POST /staff/hierarchies`: `{ name, description?, color?, icon?, discordRoleId?,
/// poleRoleId?, createPoleRole?, responsableUserId?, parentHierarchyId?,
/// separatorRoleId?, separatorStyle?, isStaff? }`. The pole goes after all the others.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let team = Team::of(&engine, &member.guild_id).await;

    let name = sent.get("name").and_then(Value::as_str);
    let Some(name) = name.filter(|name| !name.is_empty()) else {
        return Err(bad_request("api.staff_pole_name_missing"));
    };
    let mut pole = changes_in(&sent)?;
    // Neither is asked of a new pole.
    pole.enabled = NotSet;
    pole.parent_hierarchy_id = parent_in(db, &team.data_id, &sent, None).await?;
    let made = if asks_for_role(&sent) {
        let color = sent.get("color").and_then(Value::as_str);
        Some(pole_roles::create(&member.guild_id, name, color).await?)
    } else {
        None
    };
    if let Some(role_id) = &made {
        pole.pole_role_id = Set(Some(role_id.clone()));
    }
    let last = Entity::find()
        .select_only()
        .column_as(Column::SortOrder.max(), "last")
        .filter(Column::GuildId.eq(team.data_id.as_str()))
        .into_tuple::<Option<i32>>()
        .one(db)
        .await?
        .flatten();
    pole.sort_order = Set(last.unwrap_or(-1) + 1);
    pole.id = Set(short_id());
    pole.guild_id = Set(team.data_id.clone());
    let pole = match pole.insert(db).await {
        Ok(pole) => pole,
        Err(error) => {
            if let Some(role_id) = &made {
                pole_roles::undo(&member.guild_id, role_id).await;
            }
            return Err(refused_by_rule(error));
        }
    };

    let is_separated = pole.separator_style.is_some() || pole.separator_role_id.is_some();
    let separators = if is_separated {
        follow_separators(&engine, &member.guild_id).await
    } else {
        (None, None)
    };
    let details = format!("Hiérarchie créée: {}", pole.name);
    record_write(&engine, &member, "Création hiérarchie staff", &details).await;
    let answer = answer(&pole, &[], separators);
    Ok((StatusCode::CREATED, answer).into_response())
}

/// `PATCH /staff/hierarchies/{pole_id}`: only what is sent changes.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(PoleInPath { pole_id }): Path<PoleInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let team = Team::of(&engine, &member.guild_id).await;

    let mut changes = changes_in(&sent)?;
    let before = search!(Entity => Id eq pole_id.as_str(), GuildId eq team.data_id.as_str())
        .first(db)
        .await?
        .ok_or_else(not_found)?;
    changes.parent_hierarchy_id = parent_in(db, &team.data_id, &sent, Some(&pole_id)).await?;
    let made = if asks_for_role(&sent) {
        let name = sent.get("name").and_then(Value::as_str);
        let color = match sent.get("color") {
            Some(color) => color.as_str(),
            None => before.color.as_deref(),
        };
        let name = name.unwrap_or(&before.name);
        Some(pole_roles::create(&member.guild_id, name, color).await?)
    } else {
        None
    };
    if let Some(role_id) = &made {
        changes.pole_role_id = Set(Some(role_id.clone()));
    }
    changes.id = Set(pole_id);
    let pole = match changes.update(db).await {
        Ok(pole) => pole,
        Err(error) => {
            if let Some(role_id) = &made {
                pole_roles::undo(&member.guild_id, role_id).await;
            }
            return Err(refused_by_rule(error));
        }
    };
    if pole.pole_role_id != before.pole_role_id || pole.enabled != before.enabled {
        pole_roles::follow_change_aside(&team, &pole, before.pole_role_id);
    }

    let moves_separators = [
        "separatorStyle",
        "separatorRoleId",
        "poleRoleId",
        "createPoleRole",
        "name",
    ];
    let separators = if moves_separators.iter().any(|key| sent.get(key).is_some()) {
        follow_separators(&engine, &member.guild_id).await
    } else {
        (None, None)
    };
    let details = format!("Hiérarchie modifiée: {}", pole.name);
    record_write(&engine, &member, "Modification hiérarchie staff", &details).await;
    let grades = search!(grade::Entity =>
        HierarchyId eq pole.id.as_str(), Enabled eq true, desc Level, asc SortOrder)
    .all(db)
    .await?;
    Ok(answer(&pole, &grades, separators).into_response())
}

fn answer(
    pole: &Model,
    grades: &[grade::Model],
    (separators, separator_error): Separators,
) -> Json<Value> {
    Json(json!(PoleAnswer {
        hierarchy: WrittenPole {
            pole: pole.into(),
            roles: grades.iter().map(ShownGrade::from).collect(),
        },
        separators,
        separator_error,
    }))
}

/// `DELETE /staff/hierarchies/{pole_id}`: its members lose the role it gave them, the
/// grades and the poles under it stay.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(PoleInPath { pole_id }): Path<PoleInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let team = Team::of(&engine, &member.guild_id).await;

    let pole = search!(Entity => Id eq pole_id.as_str(), GuildId eq team.data_id.as_str())
        .first(db)
        .await?
        .ok_or_else(not_found)?;
    // Read first: they leave with it.
    let user_ids: Vec<String> = pole_grade::Entity::find()
        .select_only()
        .column(staff_member::Column::UserId)
        .inner_join(staff_member::Entity)
        .filter(pole_grade::Column::HierarchyId.eq(pole_id.as_str()))
        .into_tuple()
        .all(db)
        .await?;
    Entity::delete_by_id(pole_id)
        .exec(db)
        .await
        .map_err(refused_by_rule)?;
    if let Some(role_id) = pole.pole_role_id.filter(|role_id| !role_id.is_empty())
        && !user_ids.is_empty()
    {
        pole_roles::release_aside(&team, role_id, user_ids);
    }

    let details = format!("Hiérarchie supprimée: {}", pole.name);
    record_write(&engine, &member, "Suppression hiérarchie staff", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
