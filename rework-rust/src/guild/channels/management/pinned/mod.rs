//! `GET /api/dashboard/guilds/{guild_id}/channels-management/sticky`: the
//! messages the bot keeps at the bottom of a channel, in the order they were
//! set up. Below, `…/sticky/{channel_id}` removes one and `…/repost` posts it again.
//!
//! The bot counts the messages of a channel to post it again by itself, from [`kept`]; the
//! TypeScript one is told of each change.
pub mod expiry;
pub mod kept;
mod posting;
pub mod recognised;
mod settings;
mod shown;
mod webhook;

use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use crate::threads::auto_threads::{Doing, enter};
use base_bot::told::after_write::{STICKY_MESSAGE, tell_bot_about};
use base_database::db::create_or_change;
use base_discord::server_content::server;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_channels::sticky_message::{ActiveModel, Column, Entity, Model};
use guild_core::{
    access::{InGuild, Own},
    journal,
};
use posting::{Posting, Standing, post_again, take_away};
use settings::{channel_name, checked, refused, shows_otherwise, wrong_json};
pub use shown::ShownSticky;
use shown::sticky_as_json;
use webhook::remove_webhook;

const JOURNAL: &str = "Gestion des salons";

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

#[derive(Deserialize)]
pub struct ChannelInPath {
    channel_id: String,
}

/// What saving a pinned message gives: it is kept even when Discord refuses it.
#[derive(Serialize)]
pub struct Saved {
    ok: bool,
    sticky: ShownSticky,
    pub posted: bool,
    /// What Discord finds wrong in the message, empty otherwise.
    pub rejection: String,
}

/// `POST /channels-management/sticky`
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    Ok(Json(save(&engine, &member, &body).await?).into_response())
}

/// `DELETE /channels-management/sticky/{channel_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ChannelInPath { channel_id }): Path<ChannelInPath>,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Removing).await?;
    remove_from(&engine, &member, &channel_id).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `POST /channels-management/sticky/{channel_id}/repost`
pub async fn repost(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ChannelInPath { channel_id }): Path<ChannelInPath>,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    let message_id = post_in(&engine, &member, &channel_id).await?;
    Ok(Json(json!({ "ok": true, "messageId": message_id })).into_response())
}

/// Saves the message of a channel and posts it: it would otherwise show at the next
/// messages only.
pub async fn save(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<Saved, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let channel_id = text(sent.get("channelId"));
    if channel_id.is_empty() {
        return Err(refused("tv_sticky_channel_missing"));
    }
    let server = server::server(guild_id).await?;
    let known = (*server).as_ref();
    let known = known.and_then(|server| Some((server, channel_name(server, channel_id)?)));
    let Some((server, channel_name)) = known else {
        return Err(refused("tv_sticky_channel_invalid"));
    };
    let changes = checked(sent)?;

    let before = of_channel(db, guild_id, channel_id).await?;
    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        channel_id: Set(channel_id.to_string()),
        ..changes
    };
    let mut sticky = create_or_change(db, row, &[Column::GuildId, Column::ChannelId]).await?;

    // Under the bot's name again: only the webhook can remove what it posted.
    if let Some(before) = &before
        && before.webhook_enabled
        && !sticky.webhook_enabled
    {
        take_away(before).await;
        remove_webhook(db, before).await;
        sticky = ActiveModel {
            id: Set(sticky.id),
            last_message_id: Set(None),
            webhook_id: Set(None),
            webhook_token: Set(None),
            ..Default::default()
        }
        .update(db)
        .await?;
    }

    let mut outcome = Posting::Posted;
    if !sticky.enabled {
        take_away(&sticky).await;
        sticky = ActiveModel {
            id: Set(sticky.id),
            last_message_id: Set(None),
            ..Default::default()
        }
        .update(db)
        .await?;
    } else if before.is_none_or(|before| shows_otherwise(&before, &sticky)) {
        outcome = post_again(engine, server, &mut sticky, Standing::Insists).await?;
    }
    followed(engine, guild_id, channel_id, sticky.last_message_id.clone()).await;

    let state = if sticky.enabled {
        "actif"
    } else {
        "désactivé"
    };
    let pace = match sticky.idle_repost_minutes {
        0 => format!("renvoi tous les {} message(s)", sticky.message_threshold),
        minutes => format!("renvoi {minutes} min après le dernier message"),
    };
    let entry = journal::Entry {
        module: JOURNAL,
        action: &format!("Configuration du sticky de #{channel_name}"),
        details: &format!("Sticky {state}, {pace}."),
        kind: "Manuel",
        channel_id: Some(channel_id),
    };
    journal::note(db, member, entry).await;
    let (posted, rejection) = match outcome {
        Posting::Posted => (true, String::new()),
        Posting::Missed => (false, String::new()),
        Posting::Rejected(why) => (false, why),
    };
    Ok(Saved {
        ok: true,
        sticky: sticky_as_json(sticky),
        posted,
        rejection,
    })
}

/// Takes the message away, with its webhook and its settings.
pub async fn remove_from(
    engine: &AEngine,
    member: &InGuild,
    channel_id: &str,
) -> Result<(), Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let Some(sticky) = of_channel(db, guild_id, channel_id).await? else {
        return Err(not_found("tv_sticky_not_found"));
    };
    take_away(&sticky).await;
    remove_webhook(db, &sticky).await;
    Entity::delete_by_id(sticky.id).exec(db).await?;
    followed(engine, guild_id, channel_id, None).await;

    let entry = journal::Entry {
        module: JOURNAL,
        action: "Suppression d'un message sticky",
        details: &format!("Sticky du salon {channel_id} supprimé."),
        kind: "Manuel",
        channel_id: Some(channel_id),
    };
    journal::note(db, member, entry).await;
    Ok(())
}

/// Posts the message again below the others; gives its identifier.
pub async fn post_in(
    engine: &AEngine,
    member: &InGuild,
    channel_id: &str,
) -> Result<String, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let sticky = of_channel(db, guild_id, channel_id).await?;
    let Some(mut sticky) = sticky.filter(|sticky| sticky.enabled) else {
        return Err(not_found("tv_sticky_not_found_or_off"));
    };
    let failed = || Failure::named(StatusCode::BAD_GATEWAY, "tv_sticky_repost_failed", &[]);
    let server = server::server(guild_id).await?;
    let known = (*server).as_ref();
    let Some(server) = known.filter(|server| channel_name(server, channel_id).is_some()) else {
        return Err(failed());
    };
    match post_again(engine, server, &mut sticky, Standing::Insists).await? {
        Posting::Posted => {}
        Posting::Missed => return Err(failed()),
        Posting::Rejected(why) => return Err(wrong_json(&why)),
    }
    followed(engine, guild_id, channel_id, sticky.last_message_id.clone()).await;
    sticky.last_message_id.ok_or_else(failed)
}

/// The message pinned in the channel, on or off, as it is now.
pub async fn of_channel(
    db: &ADb,
    guild_id: &str,
    channel_id: &str,
) -> Result<Option<Model>, DbErr> {
    search!(Entity => GuildId eq guild_id, ChannelId eq channel_id)
        .first(db)
        .await
}

fn not_found(code: &str) -> Failure {
    Failure::named(StatusCode::NOT_FOUND, code, &[])
}

/// The bot counts anew from the message now shown, if any.
async fn followed(engine: &AEngine, guild_id: &str, channel_id: &str, message_id: Option<String>) {
    forget_server_at_once(engine, guild_id).await;
    let about = json!({ "channelId": channel_id, "messageId": message_id });
    tell_bot_about(guild_id, STICKY_MESSAGE, about);
}
