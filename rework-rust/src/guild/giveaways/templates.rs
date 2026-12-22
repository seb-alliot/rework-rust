//! `DELETE /giveaways/templates/{template_id}`: a draw kept ready to run
//! again.
use runique::{prelude::*, translation::t};
use serde_json::json;

use super::{Doing, enter};
use crate::{
    common::response::Failure,
    entities::giveaway_template::{Column, Entity},
    guild::access::Own,
};

#[derive(Deserialize)]
pub struct TemplateInPath {
    template_id: String,
}

/// `DELETE /giveaways/templates/{template_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TemplateInPath { template_id }): Path<TemplateInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::RemovingTemplate).await?;

    let removed = Entity::delete_many()
        .filter(Column::Id.eq(template_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        let why = t("api.giveaway_template_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    Ok(Json(json!({ "success": true })).into_response())
}
