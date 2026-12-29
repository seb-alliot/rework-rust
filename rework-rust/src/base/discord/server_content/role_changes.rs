//! Roles made, changed, placed and removed.
use reqwest::Method;
use runique::{
    prelude::{Deserialize, Serialize, serde_json::json},
    serde::Serializer,
};

use super::roles::{Placed, in_order, move_role, roles_of};
use crate::{
    DiscordError,
    requests::{
        api::{change, read, remove as remove_at},
        checked_id,
    },
    rights::reach::BotReach,
};

/// What a role is set to; what isn't said keeps Discord's own value, or stays.
#[derive(Clone, Default, Serialize)]
pub struct RoleSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// A new role gets those everybody has when they aren't said.
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "as_text")]
    pub permissions: Option<u128>,
    #[serde(
        rename = "colors",
        skip_serializing_if = "Option::is_none",
        serialize_with = "colors"
    )]
    pub color: Option<u32>,
    /// Whether its members are listed apart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hoist: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mentionable: Option<bool>,
    /// Its picture, written `data:image/png;base64,…`: for a server boosted
    /// enough.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unicode_emoji: Option<String>,
}

/// Adds a role; gives its identifier.
pub async fn create(
    guild_id: &str,
    settings: &RoleSettings,
    reason: &str,
) -> Result<String, DiscordError> {
    #[derive(Deserialize)]
    struct Created {
        id: String,
    }

    let answer = change(Method::POST, &roles_of(guild_id)?, settings, reason).await?;
    Ok(read::<Created>(answer).await?.id)
}

pub async fn edit(
    guild_id: &str,
    role_id: &str,
    settings: &RoleSettings,
    reason: &str,
) -> Result<(), DiscordError> {
    let path = path_of(guild_id, role_id).await?;
    change(Method::PATCH, &path, settings, reason).await?;
    Ok(())
}

/// Takes the picture or the emoji off a role.
pub async fn undecorate(guild_id: &str, role_id: &str, reason: &str) -> Result<(), DiscordError> {
    let path = path_of(guild_id, role_id).await?;
    let bare = json!({ "icon": null, "unicode_emoji": null });
    change(Method::PATCH, &path, &bare, reason).await?;
    Ok(())
}

/// Removes a role; one already gone is no failure.
pub async fn remove(guild_id: &str, role_id: &str, reason: &str) -> Result<(), DiscordError> {
    let path = match path_of(guild_id, role_id).await {
        Err(DiscordError::Refused(404)) => return Ok(()),
        path => path?,
    };
    match remove_at(&path, reason).await {
        Ok(()) | Err(DiscordError::Refused(404)) => Ok(()),
        Err(error) => Err(error),
    }
}

/// Moves a role to `position`, counted from the lowest.
pub async fn place(
    guild_id: &str,
    role_id: &str,
    position: usize,
    reason: &str,
) -> Result<(), DiscordError> {
    path_of(guild_id, role_id).await?;
    let roles = in_order(guild_id).await?;
    let from = place_of(&roles, role_id)?;
    move_role(guild_id, &roles, from, position, reason).await
}

/// Places several roles at once, each at the position given with it.
pub async fn place_several(
    guild_id: &str,
    places: &[(&str, i64)],
    reason: &str,
) -> Result<(), DiscordError> {
    #[derive(Serialize)]
    struct Place<'a> {
        id: &'a str,
        position: i64,
    }

    let ids: Vec<&str> = places.iter().map(|(id, _)| *id).collect();
    let reach = BotReach::with_roles(guild_id, &ids).await?;
    if !ids.iter().all(|id| reach.may_give(id)) {
        return Err(DiscordError::Refused(403));
    }
    let places = places.iter().map(|&(id, position)| Place { id, position });
    let places: Vec<Place> = places.collect();
    change(Method::PATCH, &roles_of(guild_id)?, &places, reason).await?;
    Ok(())
}

fn place_of(roles: &[Placed], role_id: &str) -> Result<usize, DiscordError> {
    let place = roles.iter().position(|role| role.id == role_id);
    place.ok_or(DiscordError::Refused(404))
}

/// The address of a role the bot may change.
async fn path_of(guild_id: &str, role_id: &str) -> Result<String, DiscordError> {
    let path = format!("{}/{}", roles_of(guild_id)?, checked_id(role_id)?);
    let reach = BotReach::with_roles(guild_id, &[role_id]).await?;
    if !reach.knows(role_id) {
        return Err(DiscordError::Refused(404));
    }
    if !reach.may_change(role_id) {
        return Err(DiscordError::Refused(403));
    }
    Ok(path)
}

fn as_text<S: Serializer>(permissions: &Option<u128>, out: S) -> Result<S::Ok, S::Error> {
    out.collect_str(&permissions.unwrap_or_default())
}

/// Discord's newer roles go from a color to another; the bot uses the first
/// alone.
fn colors<S: Serializer>(color: &Option<u32>, out: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Colors {
        primary_color: Option<u32>,
        secondary_color: Option<u32>,
        tertiary_color: Option<u32>,
    }

    let colors = Colors {
        primary_color: *color,
        secondary_color: None,
        tertiary_color: None,
    };
    colors.serialize(out)
}
