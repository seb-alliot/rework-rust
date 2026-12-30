//! The channel that traps spam bots: who writes there is sanctioned, at once or after a
//! delay to say that it was a mistake.
// Bot: events/honeypot.ts.
mod caught;
pub mod graces;
mod kept_graces;
pub mod mistake;
mod reinvitation;
mod sanction;
mod settings;
mod transcript;

use runique::prelude::tracing;
use twilight_model::{
    channel::message::MessageType,
    gateway::{event::Event, payload::incoming::MessageCreate},
    guild::PartialMember,
};

use crate::refused;
use base_discord::{
    requests::messages,
    rights::permissions::ADMINISTRATOR,
    server_content::server::{self, Server},
};
use base_settings::SETTINGS;
use caught::Caught;
use discord_shared::{failures::Failed, module::Heard};
use settings::Settings;

/// The button of who wrote there by mistake; the identifier of the member follows.
pub const MISTAKE: &str = "hp:mistake:";

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let Some(member) = &message.member else {
        return Ok(());
    };
    // Discord also posts in the name of a member: their arrival, their boost.
    let is_written = matches!(message.kind, MessageType::Regular | MessageType::Reply);
    if message.author.bot || !is_written {
        return Ok(());
    }
    let engine = &heard.engine;
    if let Err(failure) = graces::take_up(engine).await {
        tracing::error!(%failure, "délais du salon piège non repris");
    }

    let channel_id = message.channel_id.to_string();
    let key = caught::key_of(guild_id, &message.author.id.to_string());
    // The same text in another channel while they wait: a spam bot, for sure.
    if graces::is_repeated_elsewhere(&key, &channel_id, &message.content) {
        remove(&channel_id, &message.id.to_string()).await;
        return graces::end_by_sanction(engine, &key, None).await;
    }
    if !settings::is_trap(engine, guild_id, &channel_id).await? {
        return Ok(());
    }
    let Some(settings) = Settings::of_trap(&engine.db, guild_id, &channel_id).await? else {
        return Ok(());
    };
    if is_exempt(guild_id, message, member, &settings).await? {
        return Ok(());
    }
    let message_id = message.id.to_string();
    // Twice in the trap: no accident.
    if graces::is_waiting(&key) {
        remove(&channel_id, &message_id).await;
        return graces::end_by_sanction(engine, &key, None).await;
    }

    // Before anything is removed: the message is the proof.
    let transcript = transcript::write(&engine.db, guild_id, &channel_id).await;
    let caught = Caught::by(guild_id, message, transcript);
    if settings.honeypot_grace_seconds > 0 {
        graces::begin(engine, caught, &message_id, settings.honeypot_grace_seconds).await
    } else {
        sanction::punish(engine, &caught, Some(&message_id), &settings).await
    }
}

/// The owner of the bot, the administrators and the staff write where they want. Discord
/// silent, it can't be told, and nobody is sanctioned.
async fn is_exempt(
    guild_id: &str,
    message: &MessageCreate,
    member: &PartialMember,
    settings: &Settings,
) -> Result<bool, Failed> {
    let user_id = message.author.id.to_string();
    if SETTINGS.discord_owner_id.as_deref() == Some(user_id.as_str()) {
        return Ok(true);
    }
    let role_ids: Vec<String> = member.roles.iter().map(ToString::to_string).collect();
    if role_ids.iter().any(|id| settings.is_of_staff(id)) {
        return Ok(true);
    }
    // Not as it was a moment ago: they may have just been given a role made for them.
    let server = server::read_again(guild_id).await.map_err(refused)?;
    let Some(server) = (*server).as_ref() else {
        return Ok(true);
    };
    Ok(server.belongs_to(&user_id) || is_administrator(server, &role_ids))
}

fn is_administrator(server: &Server, role_ids: &[String]) -> bool {
    server.roles.iter().any(|role| {
        let is_theirs = server.is_everyone(role) || role_ids.contains(&role.id);
        is_theirs && role.grants(ADMINISTRATOR)
    })
}

/// Removes a message: one that stays doesn't stop the rest.
async fn remove(channel_id: &str, message_id: &str) {
    if let Err(error) = messages::remove(channel_id, message_id, "").await {
        tracing::warn!(%error, channel_id, message_id, "message du salon piège non supprimé");
    }
}
