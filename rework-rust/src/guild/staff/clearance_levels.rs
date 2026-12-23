//! `GET /staff/clearance-levels`: how far a member of the staff is trusted.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::enter;
use crate::{
    common::{format::iso_date, response::Failure},
    entities::staff_clearance_level::{Column, Entity},
    guild::{access::InGuild, network::data_server},
};

/// `GET /staff/clearance-levels`, from the lowest to the highest.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let levels = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::Rank)
        .order_by_asc(Column::Name)
        .all(db)
        .await?;
    let levels: Vec<Value> = levels
        .iter()
        .map(|level| {
            json!({
                "id": level.id,
                "guildId": level.guild_id,
                "name": level.name,
                "color": level.color,
                "rank": level.rank,
                "createdAt": iso_date(&level.created_at),
                "updatedAt": iso_date(&level.updated_at),
            })
        })
        .collect();
    Ok(Json(json!({ "levels": levels })).into_response())
}
