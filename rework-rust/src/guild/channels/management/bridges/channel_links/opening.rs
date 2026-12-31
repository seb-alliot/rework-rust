//! `POST /channel-links/direct`: a channel is linked to those of servers the member
//! administers too, created there when asked.
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::{Condition, TransactionTrait},
};

pub use super::created_channels::End;
use super::{
    super::channel_link_invites::enter_to_change,
    bridge::{Bridge, check_administers, mode_in, relay_mode_in},
    created_channels::{Wanted, create_channels, undo},
    group, linked,
    linked_channels::webhook_of,
    server_invitations,
    topics::{self, Invitations},
};
use base_discord::server_content::{channels, server};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{is_truthy, text};
use entities_channels::channel_link_group_member::{ChannelLinkMemberMode, ChannelLinkRelayMode};
use guild_core::access::Own;

/// The channels sent, or the only one as older callers name it.
fn targets_in(sent: &Value) -> Vec<Value> {
    if let Some(targets) = sent.get("targets").and_then(Value::as_array) {
        return targets.clone();
    }
    let (guild, channel) = (&sent["targetGuildId"], &sent["targetChannelId"]);
    if !is_truthy(guild) || !is_truthy(channel) {
        return Vec::new();
    }
    let mode = if is_one_way(sent) {
        "RECEIVE_ONLY"
    } else {
        "BOTH"
    };
    vec![json!({ "guildId": guild, "channelId": channel, "mode": mode })]
}

fn is_one_way(sent: &Value) -> bool {
    sent["direction"] == "UNIDIRECTIONAL"
}

async fn wanted_in(sent: &[Value], user_id: &str) -> Result<Vec<Wanted>, Failure> {
    let mut wanted = Vec::new();
    for target in sent {
        let guild_id = text(target.get("guildId"));
        let channel_id = text(target.get("channelId"));
        let is_created = target["createChannel"] == true;
        if guild_id.is_empty() || (channel_id.is_empty() && !is_created) {
            return Err(Failure::wrong("api.bridge_target_incomplete"));
        }
        check_administers(
            guild_id,
            user_id,
            Some("api.bridge_target_bot_absent"),
            "api.bridge_targets_not_managed",
        )
        .await?;
        if !is_created && !channels::is_of_server(channel_id, guild_id).await? {
            return Err(Failure::wrong("api.choice_not_on_server"));
        }
        wanted.push(Wanted {
            guild_id: guild_id.to_string(),
            channel_id: (!is_created).then(|| channel_id.to_string()),
            mode: mode_in(target.get("mode"), ChannelLinkMemberMode::Both),
        });
    }
    Ok(wanted)
}

/// Whether a bridge already goes from `source` to one of `targets`.
pub(super) async fn is_linked(db: &ADb, source: &End, targets: &[End]) -> Result<bool, DbErr> {
    let bridges: Vec<String> = search!(linked::Entity =>
        GuildId eq source.guild_id.as_str(), ChannelId eq source.channel_id.as_str())
    .into_select()
    .select_only()
    .column(linked::Column::GroupId)
    .into_tuple()
    .all(db)
    .await?;
    let others = targets.iter().fold(Condition::any(), |others, target| {
        others.add(
            Condition::all()
                .add(linked::Column::GuildId.eq(&target.guild_id))
                .add(linked::Column::ChannelId.eq(&target.channel_id)),
        )
    });
    let shared = search!(linked::Entity => GroupId in (bridges)).filter(others);
    Ok(shared.count(db).await? > 0)
}

/// What a new bridge is called, and how the messages show in it.
pub struct Style<'a> {
    pub name: Option<&'a str>,
    pub relay_mode: ChannelLinkRelayMode,
    pub relays_threads: bool,
    pub relays_polls: bool,
    /// Whether the descriptions of the channels list the others, and how; `None` leaves
    /// them alone.
    pub topics: Option<Invitations>,
    pub user_id: &'a str,
}

/// Opens a bridge from `source` to channels known to be managed by who opens it.
pub async fn link(
    engine: &AEngine,
    source: End,
    targets: Vec<End>,
    style: Style<'_>,
) -> Result<Bridge, Failure> {
    let db = &engine.db;
    let mut seen = HashSet::from([(source.guild_id.clone(), source.channel_id.clone())]);
    let mut targets = targets;
    targets.retain(|end| seen.insert((end.guild_id.clone(), end.channel_id.clone())));
    if targets.is_empty() {
        return Err(Failure::wrong("bot.y6_clink_err_need_target"));
    }
    if is_linked(db, &source, &targets).await? {
        return Err(Failure::wrong("bot.y6_clink_err_pair_linked"));
    }

    let owner_guild_id = source.guild_id.clone();
    let mut ends = Vec::with_capacity(targets.len() + 1);
    for end in std::iter::once(source).chain(targets) {
        let webhook_id = webhook_of(&end.channel_id).await;
        ends.push((end, webhook_id));
    }
    let transaction = db.begin().await?;
    let group = group::ActiveModel {
        name: Set(style.name.map(str::to_string)),
        owner_guild_id: Set(owner_guild_id),
        relay_reactions: Set(true),
        relay_threads: Set(style.relays_threads),
        relay_polls: Set(style.relays_polls),
        update_topic: Set(style.topics.is_some()),
        created_by_user_id: Set(style.user_id.to_string()),
        ..Default::default()
    };
    let group = group.insert(&transaction).await?;
    let mut members = Vec::with_capacity(ends.len());
    for (end, webhook_id) in ends {
        let member = linked::ActiveModel {
            group_id: Set(group.id.clone()),
            guild_id: Set(end.guild_id),
            channel_id: Set(end.channel_id),
            mode: Set(end.mode),
            relay_mode: Set(style.relay_mode.clone()),
            webhook_id: Set(webhook_id),
            added_by_user_id: Set(style.user_id.to_string()),
            ..Default::default()
        };
        members.push(member.insert(&transaction).await?);
    }
    transaction.commit().await?;
    let bridge = Bridge { group, members };
    bridge.forget(engine).await;
    if let Some(shown) = style.topics {
        topics::refresh(engine, &bridge.group.id, shown);
    }
    Ok(bridge)
}

/// `POST /channel-links/direct`
pub async fn open(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_change(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let user_id = member.session.user_id.as_str();
    let source_id = text(sent.get("sourceChannelId"));
    let targets = targets_in(&sent);
    if source_id.is_empty() || targets.is_empty() {
        return Err(Failure::wrong("api.bridge_incomplete"));
    }
    if !channels::is_of_server(source_id, guild_id).await? {
        return Err(Failure::wrong("api.choice_not_on_server"));
    }
    let wanted = wanted_in(&targets, user_id).await?;
    let usual = if is_one_way(&sent) {
        ChannelLinkMemberMode::SendOnly
    } else {
        ChannelLinkMemberMode::Both
    };
    let source = End {
        guild_id: guild_id.to_string(),
        channel_id: source_id.to_string(),
        mode: mode_in(sent.get("ownerMode"), usual),
    };
    let name = text(sent.get("name")).trim();
    let style = Style {
        name: (!name.is_empty()).then_some(name),
        relay_mode: relay_mode_in(sent.get("relayMode")),
        relays_threads: false,
        relays_polls: false,
        topics: Some(Invitations::Shown),
        user_id,
    };

    let mut created = Vec::new();
    let opened = async {
        let targets = create_channels(&source, wanted, &mut created).await?;
        link(&engine, source, targets, style).await
    };
    let bridge = match opened.await {
        Ok(bridge) => bridge,
        Err(failure) => {
            undo(&created).await;
            return Err(failure);
        }
    };

    let server_invite = if is_truthy(&sent["createServerInvite"]) {
        server_invitations::with_new_bridge(db, guild_id, source_id).await
    } else {
        None
    };
    // What is kept of a server doesn't tell a channel just created.
    if !created.is_empty() {
        for member in &bridge.members {
            if created.contains(&member.channel_id) {
                server::read_again(&member.guild_id).await.ok();
            }
        }
    }
    let mut shown = bridge.shown(guild_id).await?;
    shown["serverInviteUrl"] = json!(server_invite);
    Ok((StatusCode::CREATED, Json(shown)).into_response())
}
