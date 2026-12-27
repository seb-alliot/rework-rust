//! The roles of a server as they are now, and their order changed.
use reqwest::Method;
use runique::prelude::{Deserialize, Serialize, serde_json::json};

use crate::{
    DiscordError,
    requests::api::{as_bot, change},
};

#[derive(Deserialize)]
pub struct Placed {
    pub id: String,
    pub name: String,
    #[serde(default)]
    position: i64,
}

/// The roles of the server, asked now and from the lowest to the highest: two
/// roles at the same place go by age, the oldest above.
pub async fn in_order(guild_id: &str) -> Result<Vec<Placed>, DiscordError> {
    let mut roles: Vec<Placed> = as_bot(&format!("/guilds/{guild_id}/roles")).await?;
    let age = |role: &Placed| role.id.parse::<u64>().unwrap_or(0);
    roles.sort_by(|a, b| {
        a.position
            .cmp(&b.position)
            .then_with(|| age(b).cmp(&age(a)))
    });
    Ok(roles)
}

pub async fn rename(
    guild_id: &str,
    role_id: &str,
    name: &str,
    reason: &str,
) -> Result<(), DiscordError> {
    let path = format!("/guilds/{guild_id}/roles/{role_id}");
    change(Method::PATCH, &path, &json!({ "name": name }), reason).await?;
    Ok(())
}

/// Moves the role at `from` to `to` in `roles`, and tells Discord the place of
/// each one. Beyond the last place nothing moves, as with discord.js.
pub async fn move_role(
    guild_id: &str,
    roles: &[Placed],
    from: usize,
    to: usize,
    reason: &str,
) -> Result<(), DiscordError> {
    #[derive(Serialize)]
    struct Place<'a> {
        id: &'a str,
        position: usize,
    }

    let mut ids: Vec<&str> = roles.iter().map(|role| role.id.as_str()).collect();
    if from < ids.len() && to < ids.len() {
        let moved = ids.remove(from);
        ids.insert(to, moved);
    }
    let places: Vec<Place> = ids
        .into_iter()
        .enumerate()
        .map(|(position, id)| Place { id, position })
        .collect();
    let path = format!("/guilds/{guild_id}/roles");
    change(Method::PATCH, &path, &places, reason).await?;
    Ok(())
}
