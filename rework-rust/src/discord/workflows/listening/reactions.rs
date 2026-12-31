//! The reactions added and taken off by the members, and how many there are for the
//! automations that wait for a number of them.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use twilight_model::{
    channel::message::EmojiReactionType,
    gateway::{GatewayReaction, event::Event},
};

use super::{now_ms, reaction_counts as counts};
use crate::launching;
use base_database::data_server::data_server;
use base_discord::{requests::messages, server_content::server};
use discord_shared::{failures::Failed, module::Heard, turns};
use entities_automations::workflow;

pub(super) const ADDED: &str = "reaction:add";
const REMOVED: &str = "reaction:remove";
/// The trigger that waits for a number of reactions.
const MILESTONE: &str = "OnReactionMilestone";

/// What tells an emoji from the others.
fn key_of(emoji: &EmojiReactionType) -> String {
    match emoji {
        EmojiReactionType::Custom { id, .. } => id.to_string(),
        EmojiReactionType::Unicode { name } => name.clone(),
    }
}

/// As the automations name it.
fn shown(emoji: &EmojiReactionType) -> String {
    match emoji {
        EmojiReactionType::Custom {
            name: Some(name), ..
        }
        | EmojiReactionType::Unicode { name } => name.clone(),
        EmojiReactionType::Custom { id, .. } => id.to_string(),
    }
}

pub async fn on_reaction(heard: &Heard) -> Result<(), Failed> {
    let Some(guild_id) = &heard.guild_id else {
        return Ok(());
    };
    // Those of the bots count too, although they start nothing.
    let is_counted = launching::is_wanted(&heard.engine, guild_id, ADDED).await;
    match &heard.event {
        Event::ReactionAdd(added) if is_counted => add(heard, guild_id, added).await?,
        Event::ReactionRemove(gone) => {
            if is_counted {
                counts::add(gone.message_id.get(), &key_of(&gone.emoji), -1);
            }
            take_off(heard, guild_id, gone).await;
        }
        Event::ReactionRemoveAll(gone) if is_counted => counts::clear(gone.message_id.get()),
        Event::ReactionRemoveEmoji(gone) if is_counted => {
            counts::clear_one(gone.message_id.get(), &key_of(&gone.emoji));
        }
        _ => {}
    }
    Ok(())
}

fn payload_of(guild_id: &str, reaction: &GatewayReaction) -> Value {
    json!({
        "guildId": guild_id,
        "channelId": reaction.channel_id.to_string(),
        "userId": reaction.user_id.to_string(),
        "messageId": reaction.message_id.to_string(),
        "emoji": shown(&reaction.emoji),
        "timestamp": now_ms(),
    })
}

async fn add(heard: &Heard, guild_id: &str, reaction: &GatewayReaction) -> Result<(), DbErr> {
    let emoji = key_of(&reaction.emoji);
    let change = counts::add(reaction.message_id.get(), &emoji, 1);
    let member = reaction.member.as_ref();
    if member.is_some_and(|member| member.user.bot) {
        return Ok(());
    }
    let engine = &heard.engine;
    let mut payload = payload_of(guild_id, reaction);
    if let Some(author) = reaction.message_author_id {
        payload["messageAuthorId"] = json!(author.to_string());
    }
    if let Some(before) = count_before(engine, guild_id, reaction, &emoji).await? {
        payload["before"] = json!(before + change - 1);
        payload["after"] = json!(before + change);
    }
    launching::dispatch_soon(engine, guild_id, ADDED, payload);
    Ok(())
}

/// How many there were before the emoji was first heard of. Discord is only asked for a
/// message that wasn't seen being sent, where an automation waits for a number of them.
async fn count_before(
    engine: &AEngine,
    guild_id: &str,
    reaction: &GatewayReaction,
    emoji: &str,
) -> Result<Option<i64>, DbErr> {
    let message = reaction.message_id.get();
    if let Some(before) = counts::before(message, emoji) {
        return Ok(Some(before));
    }
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let waiting = search!(workflow::Entity =>
        GuildId eq data_id, Enabled eq true, TriggerType eq MILESTONE)
    .count(db)
    .await?;
    if waiting == 0 {
        return Ok(None);
    }
    let _turn = turns::wait_for_turn(format!("workflow-reactions:{message}")).await;
    if let Some(before) = counts::before(message, emoji) {
        return Ok(Some(before));
    }
    // What is heard while Discord answers may not be in its total.
    let change = counts::change(message, emoji);
    let channel_id = reaction.channel_id.to_string();
    let found = match messages::read(&channel_id, &message.to_string()).await {
        Ok(found) => found,
        Err(error) => {
            tracing::warn!(%error, guild_id, message, "réactions du message illisibles");
            None
        }
    };
    let Some(found) = found else {
        return Ok(None);
    };
    let total = found.reactions.iter().find(|one| is_of(one, emoji));
    let total = total.and_then(|one| one["count"].as_i64()).unwrap_or(0);
    let before = total - change;
    counts::learn(message, emoji, before);
    Ok(Some(before))
}

/// Whether a reaction, as Discord describes it with its message, is of this emoji.
fn is_of(reaction: &Value, emoji: &str) -> bool {
    let written = &reaction["emoji"];
    let key = written["id"].as_str().or_else(|| written["name"].as_str());
    key == Some(emoji)
}

async fn take_off(heard: &Heard, guild_id: &str, reaction: &GatewayReaction) {
    let engine = &heard.engine;
    if !launching::is_wanted(engine, guild_id, REMOVED).await {
        return;
    }
    // Discord doesn't describe who takes one off.
    let user_id = reaction.user_id.to_string();
    match server::member(guild_id, &user_id).await {
        Ok(member) => {
            if member
                .as_ref()
                .as_ref()
                .is_none_or(|member| member.user.bot)
            {
                return;
            }
        }
        Err(error) => {
            tracing::warn!(%error, guild_id, user_id, "membre qui retire une réaction illisible");
            return;
        }
    }
    let payload = payload_of(guild_id, reaction);
    launching::dispatch_soon(engine, guild_id, REMOVED, payload);
}
