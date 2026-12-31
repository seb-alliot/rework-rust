//! The channels, the threads, the roles and the invitations made, and those removed.
use runique::prelude::serde_json::{Value, json};
use twilight_model::{
    channel::Channel,
    gateway::{event::Event, payload::incoming::GuildCreate},
};

use super::{now_ms, role_names, start};
use discord_shared::{checks::failures::Failed, module::Heard};

pub async fn on_channel(heard: &Heard) -> Result<(), Failed> {
    let Some(guild_id) = &heard.guild_id else {
        return Ok(());
    };
    match &heard.event {
        // Also told of when the bot is added to a thread that was there already.
        Event::ThreadCreate(thread) if thread.newly_created == Some(true) => {
            start(heard, guild_id, "thread:create", || {
                json!({
                    "guildId": guild_id,
                    "channelId": thread.parent_id.unwrap_or(thread.id).to_string(),
                    "threadId": thread.id.to_string(),
                    "creatorId": thread.owner_id.map(|id| id.to_string()),
                    "timestamp": now_ms(),
                })
            })
            .await;
        }
        Event::ChannelCreate(made) => {
            start(heard, guild_id, "channel:create", || {
                channel(guild_id, made)
            })
            .await;
        }
        Event::ChannelDelete(gone) => {
            start(heard, guild_id, "channel:delete", || {
                channel(guild_id, gone)
            })
            .await;
        }
        _ => {}
    }
    Ok(())
}

fn channel(guild_id: &str, channel: &Channel) -> Value {
    json!({
        "guildId": guild_id,
        "channelId": channel.id.to_string(),
        "channelName": channel.name.as_deref().unwrap_or("unknown"),
        "channelType": u8::from(channel.kind),
        "timestamp": now_ms(),
    })
}

/// Those a bot makes, Kotbo first of all, start nothing.
pub async fn on_invitation(heard: &Heard) -> Result<(), Failed> {
    let Event::InviteCreate(made) = &heard.event else {
        return Ok(());
    };
    let Some(inviter) = made.inviter.as_ref().filter(|inviter| !inviter.bot) else {
        return Ok(());
    };
    let guild_id = made.guild_id.to_string();
    start(heard, &guild_id, "invite:create", || {
        json!({
            "guildId": guild_id,
            "channelId": made.channel_id.to_string(),
            "code": made.code,
            "inviterId": inviter.id.to_string(),
            "maxUses": made.max_uses,
            "maxAge": made.max_age,
            "timestamp": now_ms(),
        })
    })
    .await;
    Ok(())
}

/// Heard even where the module is off: the names must stay known until it is on again.
pub async fn on_role(heard: &Heard) -> Result<(), Failed> {
    match &heard.event {
        Event::GuildCreate(found) => {
            if let GuildCreate::Available(server) = &**found {
                role_names::learn(server.id.get(), &server.roles);
            }
        }
        Event::GuildDelete(left) => role_names::forget_server(left.id.get()),
        Event::RoleUpdate(changed) => role_names::learn(changed.guild_id.get(), [&changed.role]),
        Event::RoleCreate(made) => {
            role_names::learn(made.guild_id.get(), [&made.role]);
            let guild_id = made.guild_id.to_string();
            start(heard, &guild_id, "role:create", || {
                role(&guild_id, &made.role.id.to_string(), &made.role.name)
            })
            .await;
        }
        Event::RoleDelete(gone) => {
            let name = role_names::take(gone.guild_id.get(), gone.role_id.get());
            let guild_id = gone.guild_id.to_string();
            start(heard, &guild_id, "role:delete", || {
                let name = name.as_deref().unwrap_or_default();
                role(&guild_id, &gone.role_id.to_string(), name)
            })
            .await;
        }
        _ => {}
    }
    Ok(())
}

fn role(guild_id: &str, role_id: &str, name: &str) -> Value {
    json!({
        "guildId": guild_id,
        "roleId": role_id,
        "roleName": name,
        "timestamp": now_ms(),
    })
}
