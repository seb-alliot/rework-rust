//! `GET /staff/roles`: the grades of the staff.
use runique::prelude::Serialize;
use runique::prelude::*;

use crate::enter;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_team::staff_role::{Column, Entity, Model};
use guild_core::{access::InGuild, network::data_server};

/// A grade of the staff.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownGrade<'a> {
    id: &'a str,
    guild_id: &'a str,
    name: &'a str,
    level: i32,
    discord_role_id: Option<&'a str>,
    color: Option<&'a str>,
    sort_order: i32,
    enabled: bool,
    hierarchy_id: Option<&'a str>,
    is_responsable: bool,
    clearance_level_id: Option<&'a str>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a Model> for ShownGrade<'a> {
    fn from(role: &'a Model) -> Self {
        Self {
            id: &role.id,
            guild_id: &role.guild_id,
            name: &role.name,
            level: role.level,
            discord_role_id: role.discord_role_id.as_deref(),
            color: role.color.as_deref(),
            sort_order: role.sort_order,
            enabled: role.enabled,
            hierarchy_id: role.hierarchy_id.as_deref(),
            is_responsable: role.is_responsable,
            clearance_level_id: role.clearance_level_id.as_deref(),
            created_at: IsoDate(role.created_at),
            updated_at: IsoDate(role.updated_at),
        }
    }
}

/// What follows the write of a grade.
#[derive(Serialize)]
pub(super) struct RoleAnswer<'a> {
    role: ShownGrade<'a>,
}

impl<'a> RoleAnswer<'a> {
    pub(super) fn of(role: &'a Model) -> Self {
        Self { role: role.into() }
    }
}

#[derive(Serialize)]
pub struct RolesAnswer<'a> {
    pub roles: Vec<ShownGrade<'a>>,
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
    let roles = roles.iter().map(ShownGrade::from).collect();
    Ok(Json(RolesAnswer { roles }).into_response())
}
