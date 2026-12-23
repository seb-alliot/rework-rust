//! `/tutoring/items`: what a newcomer has to reach, for every tutoring or
//! for those of one pole and grade.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::{Doing, enter, note};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{format::iso_date, response::Failure},
    entities::tutoring_item::{Column, Entity, Model},
    guild::access::{InGuild, Own},
};

#[derive(Deserialize)]
pub struct ObjectiveInPath {
    item_id: String,
}

pub(super) fn shown(objective: &Model) -> Value {
    json!({
        "id": objective.id,
        "guildId": objective.guild_id,
        "category": objective.category,
        "title": objective.title,
        "description": objective.description,
        "sortOrder": objective.sort_order,
        "hierarchyId": objective.hierarchy_id,
        "grade": objective.grade,
        "grantRoleIds": objective.grant_role_ids.as_deref().unwrap_or_default(),
        "grantDashboardSection": objective.grant_dashboard_section,
        "createdAt": iso_date(&objective.created_at),
        "updatedAt": iso_date(&objective.updated_at),
    })
}

/// `GET /tutoring/items`, in the order the server gave them.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;

    let objectives = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::SortOrder)
        .all(db)
        .await?;
    let items: Vec<Value> = objectives.iter().map(shown).collect();
    Ok(Json(json!({ "items": items })).into_response())
}

/// `DELETE /tutoring/items/{item_id}`, with what tutorings noted about it.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ObjectiveInPath { item_id }): Path<ObjectiveInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Managing).await?;

    let Some(objective) = Entity::find()
        .filter(Column::Id.eq(item_id))
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?
    else {
        let why = t("api.tutoring_objective_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    Entity::delete_by_id(objective.id.clone()).exec(db).await?;

    let details = format!("« {} ».", objective.title);
    note(db, &member, "Objectif de tutorat supprimé", &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
