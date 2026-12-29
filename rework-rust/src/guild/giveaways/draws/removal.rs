//! `DELETE /giveaways/{giveaway_id}`: the draw goes with its announcement and its event
//! on Discord, so that nobody enters what nothing will end.
use runique::prelude::{serde_json::json, *};

use super::{Doing, DrawInPath, draw_of};
use base_discord::requests::messages;
use base_web::response::Failure;
use entities_community_life::giveaway::Entity;
use guild_core::{access::Own, mirrored_events};

/// `DELETE /giveaways/{giveaway_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(DrawInPath { giveaway_id }): Path<DrawInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let draw = draw_of(db, &member, Doing::RemovingFromDraws, &giveaway_id).await?;
    mirrored_events::remove(&member.guild_id, draw.discord_event_id.as_deref()).await;
    if let Some(message_id) = &draw.message_id
        && let Err(error) = messages::remove(&draw.channel_id, message_id, "").await
    {
        tracing::warn!(%error, message_id, "annonce de giveaway non supprimée");
    }
    Entity::delete_by_id(&draw.id).exec(db).await?;
    Ok(Json(json!({ "success": true })).into_response())
}
