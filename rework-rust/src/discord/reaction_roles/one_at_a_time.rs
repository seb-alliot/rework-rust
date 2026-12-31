//! The menus where a member has one role at a time: taking one takes the others back.

use runique::prelude::{HashSet, tokio::sync::OwnedMutexGuard, tracing};

use super::bot_access::BotAccess;
use base_discord::{members::roles, server_content::server};
use base_locks::turns;
use entities_community_life::reaction_role_menu::Model;
use guild_reaction_roles::menu_buttons::role_ids;

/// Waits until no other click of the member on the menu is being answered: each of two
/// clicks at once would miss the role the other gives, and leave both.
pub async fn wait_for_turn(user_id: &str, menu_id: &str) -> OwnedMutexGuard<()> {
    turns::wait_for_turn(format!("menu:{user_id}:{menu_id}")).await
}

/// A member who was just given a role of a menu.
pub struct Given<'a> {
    pub guild_id: &'a str,
    pub user_id: &'a str,
    pub role_id: &'a str,
    /// Their roles when they clicked.
    pub had: &'a [String],
}

/// Takes the other roles of the menu back, and gives those really taken. They leave one
/// by one: the whole list of the member written at once would undo what changes
/// meanwhile, and one the bot can't take would keep them all.
pub async fn take_others(
    given: &Given<'_>,
    menu: &Model,
    access: &BotAccess,
    reason: &str,
) -> Vec<String> {
    let Given {
        guild_id, user_id, ..
    } = *given;
    let has: HashSet<String> = match server::ask_member(guild_id, user_id).await {
        Ok(member) => member
            .iter()
            .flat_map(|member| member.role_ids())
            .map(str::to_string)
            .collect(),
        Err(error) => {
            tracing::warn!(%error, guild_id, user_id, "rôles du membre illisibles, ceux du clic sont pris");
            given.had.iter().cloned().collect()
        }
    };
    let mut seen = HashSet::new();
    let others: Vec<&str> = role_ids(menu)
        .filter(|id| *id != given.role_id && has.contains(*id) && seen.insert(*id))
        .filter(|id| matches!(access.blocker(id), Ok(None)))
        .collect();
    let mut taken: Vec<String> = Vec::new();
    for role_id in others {
        match roles::take(guild_id, user_id, role_id, reason).await {
            Ok(()) => taken.push(role_id.to_string()),
            Err(error) => {
                tracing::warn!(%error, guild_id, user_id, role_id, "rôle précédent non retiré");
            }
        }
    }
    taken
}
