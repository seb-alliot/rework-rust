//! `GET /api/dashboard/guilds/{guild_id}/channels-management/sticky`: the
//! messages the bot keeps at the bottom of a channel, in the order they were
//! set up.
//!
//! Saving one, removing it and sending it again stay with the bot, which
//! posts it on Discord.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::auto_threads::{Doing, enter};
use crate::{
    common::{
        format::{iso_date, merged},
        response::Failure,
    },
    entities::sticky_message::{Column, Entity, Model},
    guild::access::Own,
};

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;

    // A sticky names a channel of this server: it stays its own in a network.
    let stickies = Entity::find()
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .order_by_asc(Column::CreatedAt)
        .all(db)
        .await?;

    let stickies: Vec<Value> = stickies.into_iter().map(shown).collect();
    Ok(Json(json!({ "stickies": stickies })).into_response())
}

/// Everything but the webhook's token, which lets anyone write in the channel.
fn shown(sticky: Model) -> Value {
    merged([
        json!({
            "id": sticky.id,
            "guildId": sticky.guild_id,
            "channelId": sticky.channel_id,
            "enabled": sticky.enabled,
            "content": sticky.content,
            "embedEnabled": sticky.embed_enabled,
            "embedTitle": sticky.embed_title,
            "embedColor": sticky.embed_color,
            "jsonEnabled": sticky.json_enabled,
            "jsonPayload": sticky.json_payload,
        }),
        json!({
            "webhookEnabled": sticky.webhook_enabled,
            "webhookName": sticky.webhook_name,
            "webhookAvatarUrl": sticky.webhook_avatar_url,
            "webhookId": sticky.webhook_id,
            "messageThreshold": sticky.message_threshold,
            "cooldownSeconds": sticky.cooldown_seconds,
            "idleRepostMinutes": sticky.idle_repost_minutes,
            "lastMessageId": sticky.last_message_id,
            "lastPostedAt": sticky.last_posted_at.as_ref().map(iso_date),
            "createdAt": iso_date(&sticky.created_at),
            "updatedAt": iso_date(&sticky.updated_at),
        }),
    ])
}
