//! The members, roles and channels a server keeps out of all that gives levels, coins or
//! reputation at once.
use runique::prelude::tracing;

use crate::server::server_settings::ServerSettings;
use base_discord::server_content::channels;

const MODULES: [&str; 9] = [
    "leveling",
    "seasons",
    "prestige",
    "economy",
    "marketplace",
    "quests",
    "drops",
    "clans",
    "reputation",
];

pub fn is_about(module: &str) -> bool {
    MODULES.contains(&module)
}

/// Where a member acts.
#[derive(Clone, Copy)]
pub struct Place<'a> {
    pub channel_id: &'a str,
    /// The channel of a thread, or the category of a channel.
    pub parent_id: Option<&'a str>,
    pub is_thread: bool,
}

/// Whether the server keeps the member out, by name, by a role, or where they are: a
/// channel or a category listed covers all that is under it.
pub async fn is_kept_out(
    settings: &ServerSettings,
    user_id: &str,
    role_ids: &[String],
    place: Option<Place<'_>>,
) -> bool {
    let users = listed(&settings.progression_blacklist_user_ids);
    if users.iter().any(|id| id == user_id) {
        return true;
    }
    let roles = listed(&settings.progression_blacklist_role_ids);
    if roles.iter().any(|id| role_ids.contains(id)) {
        return true;
    }
    let channels = listed(&settings.progression_blacklist_channel_ids);
    let Some(place) = place.filter(|_| !channels.is_empty()) else {
        return false;
    };
    let is_listed = |channel_id: &str| channels.iter().any(|id| id == channel_id);
    if is_listed(place.channel_id) || place.parent_id.is_some_and(is_listed) {
        return true;
    }
    match place.parent_id {
        Some(parent_id) if place.is_thread => category_of(parent_id)
            .await
            .as_deref()
            .is_some_and(is_listed),
        _ => false,
    }
}

fn listed(ids: &Option<Vec<String>>) -> &[String] {
    ids.as_deref().unwrap_or_default()
}

/// The category of the channel a thread is in, which Discord doesn't tell with it.
async fn category_of(channel_id: &str) -> Option<String> {
    match channels::read(channel_id).await {
        Ok(found) => found?.parent_id,
        Err(error) => {
            tracing::warn!(%error, channel_id, "catégorie du fil inconnue");
            None
        }
    }
}
