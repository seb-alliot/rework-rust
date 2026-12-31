//! The bridges of the server: shown, changed, ended.
use runique::{prelude::*, sea_orm::IntoActiveModel};

use super::{Shown, channel_in, named, shown::Servers};
use base_database::db::now;
use base_discord::requests::messages::Embed;
use base_web::response::Failure;
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, length},
};
use discord_shared::{
    language::{said, said_counted, said_with},
    screens::{embeds::success, panels::PRIMARY},
    sending::calls::CommandCall,
};
use guild_channels::bridges::channel_links::{
    bridge::Bridge,
    changes::{end, write},
    linked_channels::leave,
};

const LONGEST_DESCRIPTION: usize = 4096;

pub async fn take_out(call: &CommandCall, guild_id: &str) -> Shown {
    let lang = call.lang;
    let channel_id = channel_in(call, "channel");
    let not_member = || Failure::wrong("bot.lnk_leave_not_member");
    let id = call.text("id").unwrap_or_default();
    let bridge = Bridge::read(&call.engine.db, id).await?;
    let bridge = bridge.ok_or_else(not_member)?;
    let removed = bridge
        .members
        .iter()
        .find(|member| member.guild_id == guild_id && member.channel_id == channel_id)
        .cloned()
        .ok_or_else(not_member)?;
    let channel = format!("<#{channel_id}>");
    let description = match leave(&call.engine, bridge, removed).await? {
        Some(left) => {
            let values = [("channel", channel.as_str()), ("id", id)];
            let told = said_with(lang, "lnk_leave_remaining", &values);
            let bridges = [left];
            let servers = Servers::of(&bridges, guild_id, lang).await;
            format!("{told}\n\n{}", servers.members(&bridges[0]))
        }
        None => said_with(lang, "lnk_leave_deleted", &[("channel", &channel)]),
    };
    Ok(success(lang, &said(lang, "lnk_leave_title"), description).await)
}

pub async fn list(call: &CommandCall, guild_id: &str) -> Shown {
    let lang = call.lang;
    let bridges = Bridge::all_of(&call.engine.db, guild_id).await?;
    if bridges.is_empty() {
        return Ok(Embed {
            description: Some(said(lang, "lnk_list_empty")),
            color: PRIMARY,
            ..Embed::default()
        });
    }
    let servers = Servers::of(&bridges, guild_id, lang).await;
    let blocks = bridges.iter().map(|bridge| {
        let group = &bridge.group;
        let state = if group.enabled { "🟢" } else { "🔴" };
        let count = bridge.members.len();
        let name = group.name.clone();
        let name = name.unwrap_or_else(|| said_counted(lang, "lnk_list_default_name", count));
        // Whole: the other commands ask for it.
        let title = format!("{state} **{name}** `{}`", group.id);
        let (members, lacking) = (servers.members(bridge), servers.lacking(bridge));
        format!("{title}\n{members}{lacking}")
    });
    let mut description = blocks.collect::<Vec<_>>().join("\n\n");
    if length(&description) > LONGEST_DESCRIPTION {
        let end = said(lang, "lnk_list_truncated");
        let kept = cut_text(&description, LONGEST_DESCRIPTION - length(&end));
        description = format!("{kept}{end}");
    }
    Ok(Embed {
        title: said(lang, "lnk_list_title"),
        description: Some(description),
        color: PRIMARY,
        footer: Some(said_counted(lang, "lnk_list_footer", bridges.len())),
        timestamp: iso_date(&now()),
        ..Embed::default()
    })
}

pub async fn status(call: &CommandCall, guild_id: &str) -> Shown {
    let lang = call.lang;
    let bridges = Bridge::all_of(&call.engine.db, guild_id).await?;
    let active = bridges.iter().filter(|bridge| bridge.group.enabled).count();
    let values = [
        ("active", active.to_string()),
        ("total", bridges.len().to_string()),
    ];
    let values = values.each_ref().map(|(key, value)| (*key, value.as_str()));
    Ok(Embed {
        title: said(lang, "lnk_status_activated_title"),
        description: Some(said_with(lang, "lnk_status_activated_desc", &values)),
        color: PRIMARY,
        timestamp: iso_date(&now()),
        ..Embed::default()
    })
}

pub async fn remove(call: &CommandCall, guild_id: &str) -> Shown {
    let lang = call.lang;
    let bridge = named(call, guild_id, "id").await?;
    let id = bridge.group.id.clone();
    end(&call.engine, bridge).await?;
    let description = said_with(lang, "lnk_removed_desc", &[("id", &id)]);
    Ok(success(lang, &said(lang, "lnk_removed_title"), description).await)
}

pub async fn configure(call: &CommandCall, guild_id: &str) -> Shown {
    let lang = call.lang;
    let mut bridge = named(call, guild_id, "id").await?;
    let mut changed = bridge.group.clone().into_active_model();
    let mut is_changed = false;
    if let Some(name) = call.text("name") {
        changed.name = Set(Some(name.to_string()));
        is_changed = true;
    }
    for (option, column) in [
        ("text", &mut changed.relay_text),
        ("images", &mut changed.relay_images),
        ("embeds", &mut changed.relay_embeds),
        ("reactions", &mut changed.relay_reactions),
        ("edits", &mut changed.relay_edits),
        ("deletes", &mut changed.relay_deletes),
        ("active", &mut changed.enabled),
        ("threads", &mut changed.relay_threads),
        ("polls", &mut changed.relay_polls),
        ("pins", &mut changed.relay_pins),
        ("update-topic", &mut changed.update_topic),
    ] {
        if let Some(chosen) = call.boolean(option) {
            *column = Set(chosen);
            is_changed = true;
        }
    }
    if !is_changed {
        return Err(Failure::wrong("bot.lnk_config_nothing"));
    }
    write(&call.engine, &mut bridge, changed).await?;

    let group = &bridge.group;
    let lines = [
        ("text", group.relay_text),
        ("images", group.relay_images),
        ("embeds", group.relay_embeds),
        ("reactions", group.relay_reactions),
        ("edits", group.relay_edits),
        ("deletes", group.relay_deletes),
        ("active", group.enabled),
        ("threads", group.relay_threads),
        ("polls", group.relay_polls),
        ("pins", group.relay_pins),
        ("topic", group.update_topic),
    ];
    let lines = lines.map(|(name, is_on)| {
        let mark = if is_on { "✅" } else { "❌" };
        said_with(lang, &format!("lnk_cfg_{name}"), &[("v", mark)])
    });
    let title = said_with(lang, "lnk_config_bridge", &[("id", &group.id)]);
    let description = format!("{title}\n\n{}", lines.join("\n"));
    Ok(success(lang, &said(lang, "lnk_config_title"), description).await)
}
