//! `/channel-links/{group_id}/members`: the channels of a bridge.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::{Condition, IntoActiveModel, TransactionTrait},
};

use super::{
    super::channel_link_invites::enter_to_change,
    bridge::{Bridge, check_administers, mode_in, not_found, relay_mode_in},
    group, linked,
    topics::{self, Invitations},
};
use base_discord::{requests::webhooks, server_content::channels};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_channels::{
    channel_link_group_member::{ChannelLinkMemberMode, ChannelLinkRelayMode},
    channel_link_group_message as copy, channel_link_group_thread as thread,
};
use guild_core::access::Own;

/// The webhook a channel receives through, made when it has none. Without one the bot
/// signs the messages itself, and tries again later.
pub(super) async fn webhook_of(channel_id: &str) -> Option<String> {
    let reason = "Cross-server channel link relay";
    match webhooks::own(channel_id, "Kotbo Link Relay", reason).await {
        Ok(webhook) => Some(webhook.id),
        Err(error) => {
            tracing::warn!(%error, channel_id, "webhook d'un pont impossible à créer");
            None
        }
    }
}

/// A channel to add to a bridge.
pub struct NewEnd<'a> {
    pub guild_id: &'a str,
    pub channel_id: &'a str,
    pub mode: ChannelLinkMemberMode,
    pub relay_mode: ChannelLinkRelayMode,
    pub added_by: &'a str,
}

/// Adds the channel, which is known to exist and to be managed by who adds it.
pub async fn join(engine: &AEngine, bridge: &mut Bridge, end: NewEnd<'_>) -> Result<(), Failure> {
    if bridge.has(end.guild_id, end.channel_id) {
        return Err(Failure::wrong("bot.y6_clink_err_already_member_short"));
    }
    let added = linked::ActiveModel {
        group_id: Set(bridge.group.id.clone()),
        guild_id: Set(end.guild_id.to_string()),
        channel_id: Set(end.channel_id.to_string()),
        mode: Set(end.mode),
        relay_mode: Set(end.relay_mode),
        webhook_id: Set(webhook_of(end.channel_id).await),
        added_by_user_id: Set(end.added_by.to_string()),
        ..Default::default()
    };
    bridge.members.push(added.insert(&engine.db).await?);
    bridge.forget(engine).await;
    if bridge.group.update_topic {
        topics::refresh(engine, &bridge.group.id, Invitations::Shown);
    }
    Ok(())
}

/// `POST /channel-links/{group_id}/members`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, group_id)): Path<(String, String)>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_change(db, &member).await?;
    let mut bridge = Bridge::of_server(db, &group_id, &member.guild_id).await?;
    let user_id = member.session.user_id.as_str();
    let (guild_id, channel_id) = (text(sent.get("guildId")), text(sent.get("channelId")));
    if guild_id.is_empty() || channel_id.is_empty() {
        return Err(Failure::wrong("api.bridge_member_incomplete"));
    }
    check_administers(
        guild_id,
        user_id,
        Some("api.bridge_bot_absent"),
        "api.bridge_added_server_not_managed",
    )
    .await?;
    if !channels::is_of_server(channel_id, guild_id).await? {
        return Err(Failure::wrong("api.choice_not_on_server"));
    }
    let end = NewEnd {
        guild_id,
        channel_id,
        mode: mode_in(sent.get("mode"), ChannelLinkMemberMode::Both),
        relay_mode: relay_mode_in(sent.get("relayMode")),
        added_by: user_id,
    };
    join(&engine, &mut bridge, end).await?;
    let shown = bridge.shown(&member.guild_id).await?;
    Ok((StatusCode::CREATED, Json(shown)).into_response())
}

/// `PATCH /channel-links/{group_id}/members/{member_id}`. The channel of another server
/// is set by who administers that one.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, group_id, member_id)): Path<(String, String, String)>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_change(db, &member).await?;
    let mut bridge = Bridge::of_server(db, &group_id, &member.guild_id).await?;
    let target = bridge.member(&member_id)?.clone();
    if target.guild_id != member.guild_id {
        let why = "api.bridge_change_not_managed";
        check_administers(&target.guild_id, &member.session.user_id, None, why).await?;
    }
    let mut changed = target.into_active_model();
    if let Some(mode) = sent.get("mode") {
        changed.mode = Set(mode_in(Some(mode), ChannelLinkMemberMode::Both));
    }
    if let Some(mode) = sent.get("relayMode") {
        changed.relay_mode = Set(relay_mode_in(Some(mode)));
    }
    if let Some(enabled) = sent.get("enabled").and_then(Value::as_bool) {
        changed.enabled = Set(enabled);
    }
    let changed = changed.update(db).await?;
    for linked in &mut bridge.members {
        if linked.id == changed.id {
            *linked = changed.clone();
        }
    }
    bridge.forget(&engine).await;
    Ok(Json(bridge.shown(&member.guild_id).await?).into_response())
}

/// Takes the channel `removed` out of its bridge, which goes with the one before the last:
/// `None` then.
pub async fn leave(
    engine: &AEngine,
    bridge: Bridge,
    removed: linked::Model,
) -> Result<Option<Bridge>, Failure> {
    let db = &engine.db;
    let group_id = bridge.group.id.as_str();
    let transaction = db.begin().await?;
    // Held: two channels taken out at once would leave a bridge with one.
    let held = search!(group::Entity => Id eq group_id)
        .into_select()
        .lock_exclusive()
        .one(&transaction)
        .await?;
    if held.is_none() {
        return Err(not_found("api.bridge_not_found"));
    }
    linked::Entity::delete_by_id(&removed.id)
        .exec(&transaction)
        .await?;
    let channel_id = removed.channel_id.as_str();
    copy::Entity::delete_many()
        .filter(copy::Column::GroupId.eq(group_id))
        .filter(
            Condition::any()
                .add(copy::Column::SourceChannelId.eq(channel_id))
                .add(copy::Column::RelayedChannelId.eq(channel_id)),
        )
        .exec(&transaction)
        .await?;
    thread::Entity::delete_many()
        .filter(thread::Column::GroupId.eq(group_id))
        .filter(
            Condition::any()
                .add(thread::Column::SourceChannelId.eq(channel_id))
                .add(thread::Column::RelayedChannelId.eq(channel_id)),
        )
        .exec(&transaction)
        .await?;
    let left = search!(linked::Entity => GroupId eq group_id, asc CreatedAt)
        .into_select()
        .all(&transaction)
        .await?;
    let is_over = left.len() < 2;
    if is_over {
        group::Entity::delete_by_id(group_id)
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;

    bridge.forget(engine).await;
    let updates_topic = bridge.group.update_topic;
    if is_over {
        if updates_topic {
            topics::clear(bridge.members);
        }
        return Ok(None);
    }
    if updates_topic {
        topics::clear(vec![removed]);
        topics::refresh(engine, group_id, Invitations::Shown);
    }
    Ok(Some(Bridge {
        members: left,
        ..bridge
    }))
}

/// `DELETE /channel-links/{group_id}/members/{member_id}`. A server may always take its
/// own channel out; the bridge goes with the one before the last.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, group_id, member_id)): Path<(String, String, String)>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_change(db, &member).await?;
    let bridge = Bridge::of_server(db, &group_id, &member.guild_id).await?;
    let removed = bridge.member(&member_id)?.clone();
    if removed.guild_id != member.guild_id {
        let why = "api.bridge_removal_not_managed";
        check_administers(&removed.guild_id, &member.session.user_id, None, why).await?;
    }
    let shown = match leave(&engine, bridge, removed).await? {
        Some(bridge) => bridge.shown(&member.guild_id).await?,
        None => Value::Null,
    };
    Ok(Json(json!({ "ok": true, "group": shown })).into_response())
}
