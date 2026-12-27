//! `GET /api/dashboard/guilds/{guild_id}/channels-management/sticky`: the
//! messages the bot keeps at the bottom of a channel, in the order they were
//! set up.
//!
//! Saving one, removing it and sending it again stay with the bot, which
//! posts it on Discord.
use runique::prelude::Serialize;
use runique::prelude::*;

use crate::threads::auto_threads::{Doing, enter};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_channels::sticky_message::{Entity, Model};
use guild_core::access::Own;

#[derive(Serialize)]
pub struct StickiesAnswer {
    pub stickies: Vec<ShownSticky>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;

    // A sticky names a channel of this server: it stays its own in a network.
    let stickies = search!(Entity => GuildId eq member.guild_id.as_str(), asc CreatedAt)
        .all(db)
        .await?;

    let stickies: Vec<_> = stickies.into_iter().map(sticky_as_json).collect();
    Ok(Json(StickiesAnswer { stickies }).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSticky {
    pub id: String,
    pub guild_id: String,
    pub channel_id: String,
    pub enabled: bool,
    pub content: String,
    pub embed_enabled: bool,
    pub embed_title: Option<String>,
    pub embed_color: String,
    pub json_enabled: bool,
    pub json_payload: Option<String>,
    pub webhook_enabled: bool,
    pub webhook_name: Option<String>,
    pub webhook_avatar_url: Option<String>,
    pub webhook_id: Option<String>,
    pub message_threshold: i32,
    pub cooldown_seconds: i32,
    pub idle_repost_minutes: i32,
    pub expires_at: Option<String>,
    pub last_message_id: Option<String>,
    pub last_posted_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// Everything but the webhook's token, which lets anyone write in the channel.
fn sticky_as_json(sticky: Model) -> ShownSticky {
    ShownSticky {
        id: sticky.id,
        guild_id: sticky.guild_id,
        channel_id: sticky.channel_id,
        enabled: sticky.enabled,
        content: sticky.content,
        embed_enabled: sticky.embed_enabled,
        embed_title: sticky.embed_title,
        embed_color: sticky.embed_color,
        json_enabled: sticky.json_enabled,
        json_payload: sticky.json_payload,
        webhook_enabled: sticky.webhook_enabled,
        webhook_name: sticky.webhook_name,
        webhook_avatar_url: sticky.webhook_avatar_url,
        webhook_id: sticky.webhook_id,
        message_threshold: sticky.message_threshold,
        cooldown_seconds: sticky.cooldown_seconds,
        idle_repost_minutes: sticky.idle_repost_minutes,
        expires_at: sticky.expires_at.as_ref().map(iso_date),
        last_message_id: sticky.last_message_id,
        last_posted_at: sticky.last_posted_at.as_ref().map(iso_date),
        created_at: iso_date(&sticky.created_at),
        updated_at: iso_date(&sticky.updated_at),
    }
}
