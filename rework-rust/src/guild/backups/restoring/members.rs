//! The members of a copy who are still there: they get their roles and their name back.
use std::collections::HashMap;

use runique::prelude::{tokio, tracing};

use base_discord::{
    members::{nickname_and_voice::rename, roles::give_and_take},
    server_content::server::{Member, ask_members, ask_server},
};

use super::new_ids::NewIds;
use crate::saved_server::SavedMember;
use base_writing::sent_values::Filled;

const REASON: &str = "Restauration depuis backup";

pub(super) async fn put_back(
    guild_id: &str,
    saved: &[SavedMember],
    gives_roles: bool,
    ids: &NewIds,
) {
    if saved.is_empty() {
        return;
    }
    let read = async { tokio::try_join!(ask_server(guild_id), ask_members(guild_id)) };
    let (server, there) = match read.await {
        Ok((Some(server), there)) => (server, there),
        Ok((None, _)) => return,
        Err(error) => {
            tracing::error!(%error, guild_id, "membres illisibles, non restaurés");
            return;
        }
    };
    let there: HashMap<&str, &Member> = there.iter().map(|member| (member.id(), member)).collect();
    // Discord gives those of the integrations itself, and everybody has the last one.
    let given_by_hand = |id: &str| {
        let role = server.roles.iter().find(|role| role.id == id);
        role.is_some_and(|role| !role.managed && !server.is_everyone(role))
    };

    for member in saved {
        let Some(here) = there.get(member.id.as_str()) else {
            continue;
        };
        if gives_roles {
            let roles = member.roles.iter().map(|id| ids.now(id));
            let missing: Vec<&str> = roles
                .filter(|id| given_by_hand(id) && !here.has_role(id))
                .collect();
            if !missing.is_empty()
                && let Err(error) = give_and_take(guild_id, &member.id, &missing, &[], REASON).await
            {
                tracing::warn!(%error, guild_id, user_id = member.id, "rôles non rendus");
                continue;
            }
        }
        let nick = member.nick.filled();
        if nick.is_some()
            && here.nick.as_deref() != nick
            && let Err(error) = rename(guild_id, &member.id, nick, REASON).await
        {
            tracing::warn!(%error, guild_id, user_id = member.id, "surnom non rendu");
        }
    }
}
