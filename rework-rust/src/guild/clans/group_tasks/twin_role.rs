//! A role emptied in one go: its twin takes its place, and Discord takes the old
//! one from everybody as it is removed.
use base64::{Engine, engine::general_purpose::STANDARD};
use runique::{prelude::*, translation::Lang};

use base_discord::{
    requests::{api::HTTP, changes::Target},
    server_content::{
        channel_rules::{RuleChange, change},
        role_changes::{RoleSettings, create, edit, place, remove},
        server::{Role, Server},
    },
};
use base_discord_people::identities::IMAGES;

/// The picture of a role, as Discord takes one.
async fn icon_of(role: &Role) -> Option<String> {
    let hash = role.icon.as_deref()?;
    let address = format!("{IMAGES}/role-icons/{}/{hash}.png", role.id);
    let answer = HTTP.get(address).send().await.ok()?;
    let picture = answer.error_for_status().ok()?.bytes().await.ok()?;
    let picture = STANDARD.encode(&picture);
    Some(format!("data:image/png;base64,{picture}"))
}

/// The emoji or the picture of the old role. Only a boosted server has them:
/// doing without is no failure.
async fn decorate(guild_id: &str, role: &Role, twin_id: &str, reason: &str) {
    let unicode_emoji = role.unicode_emoji.clone();
    let icon = if unicode_emoji.is_none() {
        icon_of(role).await
    } else {
        None
    };
    if unicode_emoji.is_none() && icon.is_none() {
        return;
    }
    let settings = RoleSettings {
        unicode_emoji,
        icon,
        ..RoleSettings::default()
    };
    if let Err(error) = edit(guild_id, twin_id, &settings, reason).await {
        tracing::warn!(%error, guild_id, "icône de rôle non reportée");
    }
}

/// What the channels allow and deny to the old role: without it, one kept for the
/// clan would close, or open to everybody.
async fn copy_rules(server: &Server, role: &Role, twin_id: &str, reason: &str) {
    let ruled = server
        .channels
        .iter()
        .filter(|channel| !channel.is_thread());
    for channel in ruled {
        let (allow, deny) = channel.rule_of(&role.id);
        if allow == 0 && deny == 0 {
            continue;
        }
        let rule = RuleChange {
            allow,
            deny,
            unset: 0,
        };
        let written = change(&channel.id, Target::Role(twin_id), (0, 0), rule, reason).await;
        if let Err(error) = written {
            let channel_id = &channel.id;
            tracing::warn!(%error, channel_id, "autorisations du rôle de clan non reportées");
        }
    }
}

/// Puts an empty twin in the place of `role`; gives its identifier, or `None`
/// when nothing changed.
pub(super) async fn swap(
    server: &Server,
    role: &Role,
    lang: &Lang,
    reason: &str,
) -> Option<String> {
    let guild_id = server.id();
    let settings = RoleSettings {
        name: Some(role.name.clone()),
        permissions: Some(role.permissions()),
        color: Some(role.color),
        hoist: Some(role.hoist),
        mentionable: Some(role.mentionable),
        ..RoleSettings::default()
    };
    let twin_id = match create(guild_id, &settings, reason).await {
        Ok(twin_id) => twin_id,
        Err(error) => {
            tracing::warn!(%error, guild_id, "rôle de clan non recréé");
            return None;
        }
    };
    let position = usize::try_from(role.position).unwrap_or(0);
    if let Err(error) = place(guild_id, &twin_id, position, reason).await {
        tracing::warn!(%error, guild_id, "rôle de clan recréé en bas de la liste");
    }
    decorate(guild_id, role, &twin_id, reason).await;
    copy_rules(server, role, &twin_id, reason).await;

    if let Err(error) = remove(guild_id, &role.id, reason).await {
        // The old role stays: better no twin than two of them.
        tracing::warn!(%error, guild_id, "ancien rôle de clan non supprimé, échange annulé");
        let reason = lang.get("bot.x3_clan_swap_cancel_reason");
        if let Err(error) = remove(guild_id, &twin_id, &reason).await {
            tracing::warn!(%error, guild_id, twin_id, "double du rôle de clan resté en place");
        }
        return None;
    }
    Some(twin_id)
}
