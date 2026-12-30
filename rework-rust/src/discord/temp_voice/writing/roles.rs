//! The writing of the roles that have no rule of their own in the module.
use runique::prelude::tracing;

use base_discord::{
    requests::changes::Target,
    rights::permissions::{ADMINISTRATOR, SEND_MESSAGES},
};
use guild_temp_voice::{open, rights::change_to, writing::writes};

use crate::{around::Around, channel::OnDiscord};

/// What a rule said of writing, and says now.
pub struct Adjusted {
    /// Of the role, the server's for `@everyone`.
    pub id: String,
    pub before: Option<bool>,
    pub after: Option<bool>,
}

/// The role the channel is reserved for; unreadable, as if there were none.
pub async fn reserved_role(around: &Around, channel_id: &str) -> Option<String> {
    let role = open::reserved_role(around.db(), channel_id).await;
    role.unwrap_or_else(|error| {
        tracing::warn!(%error, channel_id, "réservation du salon vocal illisible");
        None
    })
}

/// The roles the channel or its category has a rule about, except `apart`, `@everyone`,
/// those of the bots and of the administrators. One the server doesn't list is left alone:
/// nothing says it isn't an administrator's.
pub fn following(around: &Around, channel: &OnDiscord, apart: &[String]) -> Vec<String> {
    let server = around.server();
    let category = channel.category.iter().flat_map(|one| &one.rules);
    let mut found: Vec<String> = Vec::new();
    for rule in channel.rules.rules.iter().chain(category) {
        let id = &rule.id;
        if !rule.is_about_role || apart.contains(id) || found.contains(id) {
            continue;
        }
        let role = server.roles.iter().find(|role| role.id == *id);
        let follows = role.is_some_and(|role| {
            !server.is_everyone(role) && !role.managed && !role.grants(ADMINISTRATOR)
        });
        if follows {
            found.push(id.clone());
        }
    }
    found
}

/// Makes the writing of the roles follow the category, or else `@everyone` alone: what they
/// allow goes, but what they deny stays, which may be a sanction. Gives what changed.
pub async fn align(
    channel: &mut OnDiscord,
    role_ids: &[String],
    is_inherited: bool,
) -> Vec<Adjusted> {
    let mut adjusted = Vec::new();
    for role_id in role_ids {
        let before = writes(channel.rules.of(role_id));
        let after = if is_inherited {
            writes(channel.in_category(role_id))
        } else {
            before.filter(|writes| !writes)
        };
        adjusted.extend(set(channel, role_id, before, after).await);
    }
    adjusted
}

/// Makes the rule of a role say `after`; `None` when it does already, or is refused.
pub(super) async fn set(
    channel: &mut OnDiscord,
    role_id: &str,
    before: Option<bool>,
    after: Option<bool>,
) -> Option<Adjusted> {
    if before == after {
        return None;
    }
    let change = change_to(SEND_MESSAGES, after);
    let is_written = channel.try_to_write(Target::Role(role_id), change).await;
    is_written.then(|| Adjusted {
        id: role_id.to_string(),
        before,
        after,
    })
}
