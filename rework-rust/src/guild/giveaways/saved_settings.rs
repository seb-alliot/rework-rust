//! `DELETE /giveaways/config/presets/{preset_id}`: a configuration of the
//! draws saved under a name.
use runique::{prelude::*, translation::t};
use serde_json::json;

use super::{Doing, enter};
use crate::{
    common::response::Failure,
    entities::giveaway_config_preset::{Column, Entity},
    guild::access::Own,
};

#[derive(Deserialize)]
pub struct SavedInPath {
    preset_id: String,
}

/// `DELETE /giveaways/config/presets/{preset_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(SavedInPath { preset_id }): Path<SavedInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::RemovingSettings).await?;

    let removed = Entity::delete_many()
        .filter(Column::Id.eq(preset_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        let why = t("api.giveaway_saved_settings_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    Ok(Json(json!({ "success": true })).into_response())
}
