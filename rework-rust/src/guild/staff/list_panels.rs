//! `GET /staff/list-panels`: the messages listing the staff in the channels
//! of the server. They belong to the server itself, even inside a network.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::enter;
use crate::{
    common::{format::iso_date, response::Failure},
    entities::staff_list_panel::{Column, Entity},
    guild::access::InGuild,
};

/// `GET /staff/list-panels`, the oldest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;

    let panels = Entity::find()
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .order_by_asc(Column::CreatedAt)
        .all(db)
        .await?;
    let panels: Vec<Value> = panels
        .iter()
        .map(|panel| {
            json!({
                "id": panel.id,
                "guildId": panel.guild_id,
                "channelId": panel.channel_id,
                "messageId": panel.message_id,
                "title": panel.title,
                "hierarchyId": panel.hierarchy_id,
                "renderHash": panel.render_hash,
                "createdAt": iso_date(&panel.created_at),
                "updatedAt": iso_date(&panel.updated_at),
            })
        })
        .collect();
    Ok(Json(json!({ "panels": panels })).into_response())
}
