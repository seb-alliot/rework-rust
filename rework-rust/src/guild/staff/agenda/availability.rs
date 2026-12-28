//! `/staff-availability`: the hours of the week each member of the staff is
//! free, as `day * 24 + hour` in UTC, from Monday.
use std::collections::BTreeSet;

use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::prelude::*;
use sea_query::OnConflict;

use super::staff_only;
use crate::refused;
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use entities_team::staff_availability::{ActiveModel, Column, Entity};
use guild_core::access::{InGuild, Own};

pub const HOURS_PER_WEEK: i64 = 7 * 24;

#[derive(Serialize)]
pub struct AvailabilityAnswer {
    availabilities: Vec<FreeHours>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FreeHours {
    user_id: String,
    cells: Vec<i32>,
}

/// `GET /staff-availability`: everyone's, for the staff.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = staff_only(db, &member).await?;
    let rows: Vec<(String, Option<Vec<i32>>)> = search!(Entity => GuildId eq data_id)
        .into_select()
        .select_only()
        .columns([Column::UserId, Column::Cells])
        .into_tuple()
        .all(db)
        .await?;
    let availabilities = rows
        .into_iter()
        .map(|(user_id, cells)| FreeHours {
            user_id,
            cells: cells.unwrap_or_default(),
        })
        .collect();
    Ok(Json(AvailabilityAnswer { availabilities }).into_response())
}

/// `PUT /staff-availability`: `{ cells }`, the member's own.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = staff_only(db, &member).await?;
    let Some(sent) = sent["cells"].as_array() else {
        return Err(refused(StatusCode::BAD_REQUEST, "api.availability_invalid"));
    };
    let cells: BTreeSet<i32> = sent
        .iter()
        .filter_map(|cell| cell.as_i64())
        .filter(|cell| (0..HOURS_PER_WEEK).contains(cell))
        .filter_map(|cell| i32::try_from(cell).ok())
        .collect();
    Entity::insert(ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id),
        user_id: Set(member.session.user_id.clone()),
        cells: Set(Some(cells.into_iter().collect())),
        updated_at: Set(now()),
    })
    .on_conflict(
        OnConflict::columns([Column::GuildId, Column::UserId])
            .update_columns([Column::Cells, Column::UpdatedAt])
            .to_owned(),
    )
    .exec_without_returning(db)
    .await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
