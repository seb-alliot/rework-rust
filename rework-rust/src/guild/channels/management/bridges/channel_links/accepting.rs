//! A channel joins a bridge with a code, which opens the bridge at its first use.
use runique::{
    prelude::*,
    sea_orm::{IntoActiveModel, TransactionTrait},
};

use super::{
    bridge::Bridge,
    created_channels::End,
    group, linked,
    linked_channels::webhook_of,
    opening::is_linked,
    topics::{self, Invitations},
};
use base_database::db::now;
use base_web::response::Failure;
use entities_channels::{
    channel_link_group_member::{ChannelLinkMemberMode, ChannelLinkRelayMode},
    channel_link_invite::{self as invite, ChannelLinkDirection, ChannelLinkInviteStatus},
};

fn refused(why: &str) -> Failure {
    Failure::wrong(&format!("bot.y6_clink_err_{why}"))
}

/// The entity of the codes has modes of its own, with the same values.
fn mode_of(code: &invite::Model) -> ChannelLinkMemberMode {
    match code.member_mode {
        invite::ChannelLinkMemberMode::Both => ChannelLinkMemberMode::Both,
        invite::ChannelLinkMemberMode::SendOnly => ChannelLinkMemberMode::SendOnly,
        invite::ChannelLinkMemberMode::ReceiveOnly => ChannelLinkMemberMode::ReceiveOnly,
    }
}

fn relay_mode_of(code: &invite::Model) -> ChannelLinkRelayMode {
    match code.relay_mode {
        invite::ChannelLinkRelayMode::Webhook => ChannelLinkRelayMode::Webhook,
        invite::ChannelLinkRelayMode::Embed => ChannelLinkRelayMode::Embed,
    }
}

/// Refuses a code that lets nobody in any more.
async fn check_usable(db: &impl ConnectionTrait, code: &invite::Model) -> Result<(), Failure> {
    if code.status != ChannelLinkInviteStatus::Pending {
        return Err(refused("invite_used"));
    }
    if code.expires_at < now() {
        let mut ended = code.clone().into_active_model();
        ended.status = Set(ChannelLinkInviteStatus::Expired);
        ended.update(db).await?;
        return Err(refused("invite_expired"));
    }
    if code.uses >= code.max_uses {
        return Err(refused("invite_maxed"));
    }
    Ok(())
}

/// Links the channel to the bridge of the code, `code` being in capitals.
// Bot: channelLinkService.ts, `acceptLinkInvite`.
pub async fn accept(
    engine: &AEngine,
    code: &str,
    guild_id: &str,
    channel_id: &str,
) -> Result<Bridge, Failure> {
    let db = &engine.db;
    let found = search!(invite::Entity => Code eq code).first(db).await?;
    let found = found.ok_or_else(|| refused("invalid_code"))?;
    check_usable(db, &found).await?;
    if found.guild_id == guild_id && found.channel_id == channel_id {
        return Err(refused("self_link"));
    }
    let inviter = End {
        guild_id: found.guild_id.clone(),
        channel_id: found.channel_id.clone(),
        mode: match found.direction {
            ChannelLinkDirection::Unidirectional => ChannelLinkMemberMode::SendOnly,
            ChannelLinkDirection::Bidirectional => ChannelLinkMemberMode::Both,
        },
    };
    let invited = End {
        guild_id: guild_id.to_string(),
        channel_id: channel_id.to_string(),
        mode: mode_of(&found),
    };
    // A second code between the same channels would send each message twice.
    if found.group_id.is_none() && is_linked(db, &inviter, std::slice::from_ref(&invited)).await? {
        return Err(refused("already_bridged"));
    }
    // Discord is asked first: nothing is locked meanwhile.
    let inviter_webhook = match found.group_id {
        Some(_) => None,
        None => webhook_of(&inviter.channel_id).await,
    };
    let invited_webhook = webhook_of(channel_id).await;

    let transaction = db.begin().await?;
    // Held and read again: a code used by two servers at once opens one bridge, and lets
    // in no more servers than it says.
    let held = search!(invite::Entity => Id eq found.id.as_str())
        .into_select()
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let held = held.ok_or_else(|| refused("invite_used"))?;
    if held.status != ChannelLinkInviteStatus::Pending || held.uses >= held.max_uses {
        return Err(refused("invite_used"));
    }
    let linked = |group_id: &str, end: End, webhook_id: Option<String>| linked::ActiveModel {
        group_id: Set(group_id.to_string()),
        guild_id: Set(end.guild_id),
        channel_id: Set(end.channel_id),
        mode: Set(end.mode),
        relay_mode: Set(relay_mode_of(&held)),
        webhook_id: Set(webhook_id),
        added_by_user_id: Set(held.created_by_user_id.clone()),
        ..Default::default()
    };
    let group_id = match &held.group_id {
        Some(group_id) => {
            let is_there = search!(linked::Entity =>
                GroupId eq group_id.as_str(), GuildId eq guild_id, ChannelId eq channel_id)
            .into_select()
            .one(&transaction)
            .await?;
            if is_there.is_some() {
                return Err(refused("already_member"));
            }
            group_id.clone()
        }
        None => {
            let group = group::ActiveModel {
                owner_guild_id: Set(held.guild_id.clone()),
                relay_text: Set(held.relay_text),
                relay_images: Set(held.relay_images),
                relay_embeds: Set(held.relay_embeds),
                relay_reactions: Set(held.relay_reactions),
                relay_edits: Set(held.relay_edits),
                relay_deletes: Set(held.relay_deletes),
                relay_threads: Set(held.relay_threads),
                relay_polls: Set(held.relay_polls),
                relay_pins: Set(held.relay_pins),
                created_by_user_id: Set(held.created_by_user_id.clone()),
                ..Default::default()
            };
            let group = group.insert(&transaction).await?;
            let first = linked(&group.id, inviter, inviter_webhook);
            first.insert(&transaction).await?;
            group.id
        }
    };
    let joined = linked(&group_id, invited, invited_webhook);
    joined.insert(&transaction).await?;
    let uses = held.uses + 1;
    let is_over = uses >= held.max_uses;
    let mut used = held.into_active_model();
    used.group_id = Set(Some(group_id.clone()));
    used.uses = Set(uses);
    if is_over {
        used.status = Set(ChannelLinkInviteStatus::Accepted);
    }
    used.update(&transaction).await?;
    transaction.commit().await?;

    let bridge = Bridge::read(db, &group_id).await?;
    let bridge = bridge.ok_or_else(|| refused("bridge_not_found"))?;
    bridge.forget(engine).await;
    if bridge.group.update_topic {
        topics::refresh(engine, &group_id, Invitations::Shown);
    }
    Ok(bridge)
}
