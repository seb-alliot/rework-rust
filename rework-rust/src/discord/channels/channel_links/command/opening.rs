//! A bridge opened or joined.
use runique::prelude::*;

use super::{
    Shown, channel_in, named,
    shown::{Servers, mode_name, relay_mode_name},
};
use base_discord::{
    requests::messages::Embed,
    server_content::server::{self, Server},
};
use base_web::response::Failure;
use base_writing::format::{is_discord_id, iso_date};
use discord_shared::{
    language::{said, said_with},
    screens::{embeds::success, panels::SUCCESS},
    sending::calls::CommandCall,
};
use entities_channels::{
    channel_link_group_member::{ChannelLinkMemberMode, ChannelLinkRelayMode},
    channel_link_invite as invite,
};
use guild_channels::bridges::{
    channel_link_invites::save_code,
    channel_links::{
        Invitations,
        accepting::accept,
        bridge::{Bridge, check_administers},
        linked_channels::{NewEnd, join},
        opening::{End, Style, link},
        server_invitations::with_code,
    },
};

/// Which way messages go through the channel, both when nothing is chosen.
fn mode_in(call: &CommandCall) -> ChannelLinkMemberMode {
    match call.text("participation") {
        Some("SEND_ONLY") => ChannelLinkMemberMode::SendOnly,
        Some("RECEIVE_ONLY") => ChannelLinkMemberMode::ReceiveOnly,
        _ => ChannelLinkMemberMode::Both,
    }
}

/// What the channel in front does when this one does `mode`.
fn mirrored(mode: &ChannelLinkMemberMode) -> ChannelLinkMemberMode {
    match mode {
        ChannelLinkMemberMode::SendOnly => ChannelLinkMemberMode::ReceiveOnly,
        ChannelLinkMemberMode::ReceiveOnly => ChannelLinkMemberMode::SendOnly,
        ChannelLinkMemberMode::Both => ChannelLinkMemberMode::Both,
    }
}

fn relay_mode_in(call: &CommandCall) -> ChannelLinkRelayMode {
    match call.text("mode") {
        Some("EMBED") => ChannelLinkRelayMode::Embed,
        _ => ChannelLinkRelayMode::Webhook,
    }
}

pub async fn invite(call: &CommandCall, guild_id: &str) -> Shown {
    let (db, lang) = (&call.engine.db, call.lang);
    let channel_id = channel_in(call, "channel");
    let group_id = match call.text("bridge") {
        Some(_) => Some(named(call, guild_id, "bridge").await?.group.id),
        None => None,
    };
    let (mode, relay_mode) = (mode_in(call), relay_mode_in(call));
    // The entity of the codes has modes of its own, with the same values.
    let asked = invite::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        channel_id: Set(channel_id.clone()),
        group_id: Set(group_id.clone()),
        member_mode: Set(match mode {
            ChannelLinkMemberMode::Both => invite::ChannelLinkMemberMode::Both,
            ChannelLinkMemberMode::SendOnly => invite::ChannelLinkMemberMode::SendOnly,
            ChannelLinkMemberMode::ReceiveOnly => invite::ChannelLinkMemberMode::ReceiveOnly,
        }),
        relay_mode: Set(match relay_mode {
            ChannelLinkRelayMode::Webhook => invite::ChannelLinkRelayMode::Webhook,
            ChannelLinkRelayMode::Embed => invite::ChannelLinkRelayMode::Embed,
        }),
        relay_text: Set(true),
        relay_images: Set(true),
        relay_embeds: Set(false),
        relay_reactions: Set(false),
        relay_edits: Set(true),
        relay_deletes: Set(true),
        relay_pins: Set(true),
        created_by_user_id: Set(call.user_id.clone()),
        ..Default::default()
    };
    let made = save_code(db, asked, call.integer("uses").unwrap_or(1)).await?;
    let server_invite = if call.boolean("server-invite") == Some(true) {
        with_code(db, guild_id, &channel_id).await
    } else {
        None
    };

    let code = made.code.as_str();
    let ends = format!("<t:{}:R>", made.expires_at.and_utc().timestamp());
    let how = if made.max_uses > 1 {
        "lnk_invite_multi"
    } else {
        "lnk_invite_single"
    };
    let line = |text: &str, key: &str, value: &str| said_with(lang, text, &[(key, value)]);
    let mut lines = vec![
        line("lnk_invite_code", "code", code),
        line("lnk_invite_channel", "channel", &format!("<#{channel_id}>")),
        match &group_id {
            Some(id) => line("lnk_invite_bridge", "id", id),
            None => said(lang, "lnk_invite_bridge_new"),
        },
        line("lnk_invite_participation", "mode", &mode_name(lang, &mode)),
        line("lnk_mode_line", "mode", &relay_mode_name(lang, &relay_mode)),
        line("lnk_invite_uses", "uses", &made.max_uses.to_string()),
        line("lnk_invite_expires", "date", &ends),
        String::new(),
        line(how, "code", code),
    ];
    if let Some(url) = server_invite {
        lines.push(String::new());
        lines.push(line("lnk_invite_server_invite", "url", &url));
    }
    Ok(Embed {
        title: said(lang, "lnk_invite_title"),
        description: Some(lines.join("\n")),
        color: SUCCESS,
        timestamp: iso_date(&made.created_at),
        ..Embed::default()
    })
}

/// The bridge just changed: its channels, then `rest`, then what they lack.
async fn told(
    call: &CommandCall,
    guild_id: &str,
    title: &str,
    bridge: Bridge,
    rest: impl FnOnce(&str) -> String,
) -> Embed {
    let bridges = [bridge];
    let servers = Servers::of(&bridges, guild_id, call.lang).await;
    let [bridge] = &bridges;
    let (members, lacking) = (servers.members(bridge), servers.lacking(bridge));
    let description = format!("{}{lacking}", rest(&members));
    success(call.lang, &said(call.lang, title), description).await
}

pub async fn accept_code(call: &CommandCall, guild_id: &str) -> Shown {
    let lang = call.lang;
    let code = call.text("code").unwrap_or_default().trim().to_uppercase();
    let channel_id = channel_in(call, "channel");
    let bridge = accept(&call.engine, &code, guild_id, &channel_id).await?;
    let id = said_with(lang, "lnk_bridge_id", &[("id", &bridge.group.id)]);
    let channel = format!("<#{channel_id}>");
    let joined = said_with(lang, "lnk_accept_joined", &[("channel", &channel)]);
    let rest = |members: &str| format!("{joined}\n\n{members}\n\n{id}");
    Ok(told(call, guild_id, "lnk_accept_title", bridge, rest).await)
}

/// What both ways of opening a bridge at once are given.
async fn open(
    call: &CommandCall,
    guild_id: &str,
    source_id: String,
    (target_guild_id, target_id): (&str, &str),
) -> Result<Bridge, Failure> {
    let mode = mode_in(call);
    let target = End {
        guild_id: target_guild_id.to_string(),
        channel_id: target_id.to_string(),
        mode: mirrored(&mode),
    };
    let source = End {
        guild_id: guild_id.to_string(),
        channel_id: source_id,
        mode,
    };
    let style = Style {
        name: call.text("name"),
        relay_mode: relay_mode_in(call),
        relays_threads: call.boolean("threads").unwrap_or(false),
        relays_polls: call.boolean("polls").unwrap_or(false),
        topics: updates_topics(call).then(|| match call.boolean("topic-link") {
            Some(false) => Invitations::Hidden,
            _ => Invitations::Shown,
        }),
        user_id: &call.user_id,
    };
    link(&call.engine, source, vec![target], style).await
}

fn updates_topics(call: &CommandCall) -> bool {
    call.boolean("update-topic").unwrap_or(true)
}

pub async fn link_own(call: &CommandCall, guild_id: &str) -> Shown {
    let lang = call.lang;
    let source_id = channel_in(call, "source-channel");
    let target_id = channel_in(call, "target-channel");
    if source_id == target_id {
        return Err(Failure::wrong("bot.lnk_same_channel"));
    }
    let bridge = open(call, guild_id, source_id, (guild_id, &target_id)).await?;
    let mode = relay_mode_name(lang, &relay_mode_in(call));
    let mode = said_with(lang, "lnk_mode_line", &[("mode", &mode)]);
    let topic = if updates_topics(call) {
        said(lang, "lnk_topic_updated")
    } else {
        String::new()
    };
    let id = said_with(lang, "lnk_id_line", &[("id", &bridge.group.id)]);
    let rest = |members: &str| format!("{members}\n{mode}{topic}\n{id}");
    Ok(told(call, guild_id, "lnk_linked_title", bridge, rest).await)
}

/// The server `id` as the bot sees it, `None` when it isn't there.
async fn server_named(id: &str) -> Result<Arc<Option<Server>>, Failure> {
    if !is_discord_id(id) {
        return Ok(Arc::new(None));
    }
    Ok(server::server(id).await?)
}

fn has_text_channel(server: &Server, channel_id: &str) -> bool {
    let channel = server.channel(channel_id);
    channel.is_some_and(|channel| channel.takes_messages())
}

/// Refuses a channel of another server the member doesn't administer.
async fn check_other(call: &CommandCall, here: &str, other: &str) -> Result<(), Failure> {
    if other == here {
        return Ok(());
    }
    check_administers(other, &call.user_id, None, "bot.y6_clink_err_not_admin").await
}

pub async fn link_directly(call: &CommandCall, guild_id: &str) -> Shown {
    let lang = call.lang;
    let target_guild_id = call.text("target-server").unwrap_or_default().trim();
    let target_id = call.text("target-channel").unwrap_or_default().trim();
    let server = server_named(target_guild_id).await?;
    let Some(server) = &*server else {
        return Err(Failure::wrong("bot.lnk_bot_not_in_target"));
    };
    if !has_text_channel(server, target_id) {
        return Err(Failure::wrong("bot.lnk_target_not_text"));
    }
    check_other(call, guild_id, target_guild_id).await?;
    let source_id = channel_in(call, "source-channel");
    let bridge = open(call, guild_id, source_id, (target_guild_id, target_id)).await?;
    let mode = match relay_mode_in(call) {
        ChannelLinkRelayMode::Webhook => "Webhook",
        ChannelLinkRelayMode::Embed => "Embed",
    };
    let mode = said_with(lang, "lnk_mode_line", &[("mode", mode)]);
    let id = said_with(lang, "lnk_id_line", &[("id", &bridge.group.id)]);
    let hint = said_with(lang, "lnk_direct_hint", &[("id", &bridge.group.id)]);
    let rest = |members: &str| format!("{members}\n\n{mode}\n{id}\n\n{hint}");
    Ok(told(call, guild_id, "lnk_direct_title", bridge, rest).await)
}

pub async fn add(call: &CommandCall, guild_id: &str) -> Shown {
    let mut bridge = named(call, guild_id, "id").await?;
    let added_guild_id = call.text("server").unwrap_or_default().trim();
    let channel_id = call.text("channel").unwrap_or_default().trim();
    let server = server_named(added_guild_id).await?;
    let is_there = (*server)
        .as_ref()
        .is_some_and(|server| has_text_channel(server, channel_id));
    if !is_there {
        return Err(Failure::wrong("bot.lnk_add_not_found"));
    }
    check_other(call, guild_id, added_guild_id).await?;
    let end = NewEnd {
        guild_id: added_guild_id,
        channel_id,
        mode: mode_in(call),
        relay_mode: relay_mode_in(call),
        added_by: &call.user_id,
    };
    join(&call.engine, &mut bridge, end).await?;
    let rest = |members: &str| members.to_string();
    Ok(told(call, guild_id, "lnk_add_title", bridge, rest).await)
}
