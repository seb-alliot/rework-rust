//! `/staff/list-panels`: the messages listing the staff in the channels of the
//! server. Posting one and writing it again stay with the bot. They belong to the server itself, even inside a network.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{enter, refused};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{format::iso_date, response::Failure},
    discord::api,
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

#[derive(Deserialize)]
pub struct PanelInPath {
    panel_id: String,
}

/// `DELETE /staff/list-panels/{panel_id}`, with its message on Discord.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(PanelInPath { panel_id }): Path<PanelInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;

    let Some(panel) = Entity::find_by_id(panel_id.as_str())
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .one(db)
        .await?
    else {
        let why = "bot.x9_stafflist_err_panel_not_found";
        return Err(refused(StatusCode::NOT_FOUND, why));
    };
    if let Some(message_id) = &panel.message_id {
        let message = format!("/channels/{}/messages/{message_id}", panel.channel_id);
        // The message may be gone already, or its channel closed to the bot.
        if let Err(error) = api::remove(&message, "").await {
            tracing::warn!(%error, "message d'un panneau de staff non supprimé");
        }
    }
    Entity::delete_by_id(panel_id).exec(db).await?;

    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
