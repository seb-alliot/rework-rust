//! `…/staff-server/{link_id}/mappings`: which Discord role of the staff
//! server stands for which role of the community's.
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t};

use super::{enter_to_remove, own_link};
use crate::{
    cache::shared_with_bot::forget_server_at_once, common::response::Failure,
    entities::staff_server_role_mapping as mapping, guild::access::Own,
};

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
    Ok(Json(json!({ "ok": true })).into_response())
}
