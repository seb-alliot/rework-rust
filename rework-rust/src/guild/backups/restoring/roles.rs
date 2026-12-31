//! The roles of a copy: those of the same name take back what they were, the others are
//! made again.
use runique::prelude::tracing;

use base_discord::{
    DiscordError,
    server_content::{
        role_changes::{RoleSettings, create, edit, place, undecorate},
        roles::in_order,
        server::{Role, ask_server},
    },
};
use base_discord_people::identities::IMAGES;

use super::{expressions::picture_at, new_ids::NewIds};
use crate::saved_server::SavedRole;
use base_writing::sent_values::Filled;

pub(super) async fn put_back(guild_id: &str, saved: &[SavedRole], ids: &mut NewIds) {
    let there = match ask_server(guild_id).await {
        Ok(Some(server)) => server.roles,
        Ok(None) => return,
        Err(error) => {
            tracing::error!(%error, guild_id, "rôles illisibles, non restaurés");
            return;
        }
    };
    for role in saved {
        let found = there.iter().find(|known| known.name == role.name);
        let done = match found {
            Some(found) => {
                ids.add(&role.id, &found.id);
                change(guild_id, found, role).await
            }
            None => match make(guild_id, role).await {
                Ok(id) => {
                    ids.add(&role.id, &id);
                    move_to_its_place(guild_id, &id, role.position).await
                }
                Err(error) => Err(error),
            },
        };
        if let Err(error) = done {
            tracing::warn!(%error, guild_id, role = role.name, "rôle non restauré");
        }
    }
}

async fn settings_of(role: &SavedRole) -> Result<RoleSettings, DiscordError> {
    // A permission that can't be read must not become another one.
    let permissions = role.permissions.parse::<u128>();
    let permissions = permissions.map_err(|_| DiscordError::Refused(400))?;
    let unicode_emoji = role.unicode_emoji.clone().filter(|emoji| !emoji.is_empty());
    let icon = role.icon.filled();
    // Discord may have forgotten the picture of a removed role: it goes without.
    let icon = match icon {
        Some(hash) => picture_at(&format!("{IMAGES}/role-icons/{}/{hash}.png", role.id)).await,
        None => None,
    };
    Ok(RoleSettings {
        name: Some(role.name.clone()),
        permissions: Some(permissions),
        color: Some(role.color),
        hoist: Some(role.hoist),
        mentionable: Some(role.mentionable),
        icon: icon.map(|picture| picture.as_address()),
        unicode_emoji,
    })
}

async fn change(guild_id: &str, found: &Role, saved: &SavedRole) -> Result<(), DiscordError> {
    move_to_its_place(guild_id, &found.id, saved.position).await?;
    let is_same_icon = found.icon == saved.icon && found.unicode_emoji == saved.unicode_emoji;
    let mut settings = settings_of(saved).await?;
    if is_same_icon {
        (settings.icon, settings.unicode_emoji) = (None, None);
    }
    let is_bare = |text: &Option<String>| text.as_deref().is_none_or(str::is_empty);
    if !is_same_icon && is_bare(&saved.icon) && is_bare(&saved.unicode_emoji) {
        undecorate(guild_id, &found.id, "").await?;
    }
    edit(guild_id, &found.id, &settings, "").await
}

/// Only a boosted server takes a picture: without it, the role is still worth making.
async fn make(guild_id: &str, saved: &SavedRole) -> Result<String, DiscordError> {
    let settings = settings_of(saved).await?;
    let is_plain = settings.icon.is_none() && settings.unicode_emoji.is_none();
    match create(guild_id, &settings, "").await {
        Err(DiscordError::Refused(400 | 403)) if !is_plain => {
            let plain = RoleSettings {
                icon: None,
                unicode_emoji: None,
                ..settings
            };
            create(guild_id, &plain, "").await
        }
        made => made,
    }
}

async fn move_to_its_place(
    guild_id: &str,
    role_id: &str,
    position: i64,
) -> Result<(), DiscordError> {
    // The lowest place is that of the role everybody has.
    let Some(position) = usize::try_from(position).ok().filter(|place| *place > 0) else {
        return Ok(());
    };
    let roles = in_order(guild_id).await?;
    if roles.get(position).is_some_and(|role| role.id == role_id) {
        return Ok(());
    }
    place(guild_id, role_id, position, "").await
}
