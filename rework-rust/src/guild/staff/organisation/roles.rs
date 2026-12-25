//! `GET /staff/roles`: the grades of the staff.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::enter;
use base::common::{web::response::Failure, writing::format::iso_date};
use entities_team::staff_role::{Column, Entity, Model};
use guild_core::{access::InGuild, network::data_server};

pub fn role_as_json(role: &Model) -> Value {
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

#[derive(Serialize)]
pub struct RolesAnswer {
    pub roles: Vec<Value>,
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
    let roles: Vec<_> = roles.iter().map(role_as_json).collect();
    Ok(Json(RolesAnswer { roles }).into_response())
}
