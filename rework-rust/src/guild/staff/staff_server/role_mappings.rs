//! `…/staff-server/{link_id}/mappings`: which Discord role of the staff
//! server stands for which role of the community's.
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
};

use super::{enter_to_configure, enter_to_remove, own_link, shown_link::ShownMapping};
use base_discord::server_content::server::server;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{
    request::JsonBody,
    response::{Failure, done, refused_by_rule},
};
use entities_team::staff_server_role_mapping as mapping;
use guild_core::access::Own;

#[derive(Deserialize)]
pub struct LinkInPath {
    link_id: String,
}

/// Whether the server has the role; no role at all is fine too.
async fn is_role_of(guild_id: &str, role_id: Option<&str>) -> Result<bool, Failure> {
    let Some(role_id) = role_id.filter(|id| !id.is_empty()) else {
        return Ok(true);
    };
    let server = server(guild_id).await?;
    let roles = (*server).as_ref().map(|server| &server.roles);
    Ok(roles.is_some_and(|roles| roles.iter().any(|role| role.id == role_id)))
}

/// `POST /staff-server/{link_id}/mappings`: `{ staffRoleId?,
/// mainDiscordRoleId?, staffDiscordRoleId? }`. Each role has to be one of its
/// own server.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LinkInPath { link_id }): Path<LinkInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_configure(db, &member).await?;
    let (main_id, staff_id) = own_link(db, &member.guild_id, &link_id).await?;

    let named = |field: &str| sent.get(field).and_then(Value::as_str);
    let (main_role, staff_role) = (named("mainDiscordRoleId"), named("staffDiscordRoleId"));
    let (main_known, staff_known) = tokio::try_join!(
        is_role_of(&main_id, main_role),
        is_role_of(&staff_id, staff_role)
    )?;
    if !main_known || !staff_known {
        let why = t("api.staff_link_role_not_found");
        return Err(Failure::wrong_saying(&why));
    }
    let mapping = write(db, &link_id, named("staffRoleId"), main_role, staff_role).await;
    let mapping = mapping.map_err(refused_by_rule)?;

    forget_server_at_once(&engine, &member.guild_id).await;
    Ok((StatusCode::CREATED, Json(ShownMapping::from(&mapping))).into_response())
}

/// Makes `main_role` of the community's server and `staff_role` of the staff's stand for
/// each other.
pub async fn write(
    db: &ADb,
    link_id: &str,
    grade_id: Option<&str>,
    main_role: Option<&str>,
    staff_role: Option<&str>,
) -> Result<mapping::Model, DbErr> {
    let mapping = mapping::ActiveModel {
        link_id: Set(link_id.to_string()),
        staff_role_id: Set(grade_id.map(str::to_string)),
        main_discord_role_id: Set(main_role.map(str::to_string)),
        staff_discord_role_id: Set(staff_role.map(str::to_string)),
        ..Default::default()
    };
    mapping.insert(db).await
}

#[derive(Deserialize)]
pub struct MappingInPath {
    link_id: String,
    mapping_id: String,
}

/// `DELETE /staff-server/{link_id}/mappings/{mapping_id}`: the mapping has to
/// be one of this link, itself one of this server.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<MappingInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_remove(db, &member).await?;
    own_link(db, &member.guild_id, &path.link_id).await?;
    let removed = mapping::Entity::delete_many()
        .filter(mapping::Column::Id.eq(path.mapping_id.as_str()))
        .filter(mapping::Column::LinkId.eq(path.link_id.as_str()))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        let why = t("api.staff_link_mapping_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(done())
}
