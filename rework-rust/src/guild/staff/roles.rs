//! `GET /staff/roles`: the grades of the staff.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::enter;
use crate::{
    common::{format::iso_date, response::Failure},
    entities::staff_role::{Column, Entity, Model},
    guild::{access::InGuild, network::data_server},
};

pub(in crate::guild) fn shown(role: &Model) -> Value {
    json!({
        "id": role.id,
        "guildId": role.guild_id,
        "name": role.name,
        "level": role.level,
        "discordRoleId": role.discord_role_id,
        "color": role.color,
        "sortOrder": role.sort_order,
        "enabled": role.enabled,
        "hierarchyId": role.hierarchy_id,
        "isResponsable": role.is_responsable,
        "clearanceLevelId": role.clearance_level_id,
        "createdAt": iso_date(&role.created_at),
        "updatedAt": iso_date(&role.updated_at),
    })
}

/// `GET /staff/roles`, the highest grade first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let roles = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Enabled.eq(true))
        .order_by_desc(Column::Level)
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::CreatedAt)
        .all(db)
        .await?;
    let roles: Vec<Value> = roles.iter().map(shown).collect();
    Ok(Json(json!({ "roles": roles })).into_response())
}
