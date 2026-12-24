//! What a support team is made of, kept so that a page that asks ten things at
//! once doesn't ask Discord ten times: the roles of who opens it, for a few
//! seconds only, and the names of those who hold its roles, for a minute.
use std::{
    sync::{Arc, LazyLock},
    time::Duration,
};

use crate::discord::{
    DiscordError,
    requests::recent::{Recent, STALE_TTL},
    server_content::server::{self, Member},
};

const KEPT: Duration = Duration::from_secs(60);

/// A role taken back closes the cell this fast: a page barely loads in it.
const ROLES_KEPT: Duration = Duration::from_secs(5);

/// The identifier of each one, and the name they show on the server.
pub type Holders = Vec<(String, String)>;

static HOLDERS: LazyLock<Recent<Holders>> = LazyLock::new(|| Recent::new(KEPT, STALE_TTL));

static OPENING: LazyLock<Recent<Option<Member>>> =
    LazyLock::new(|| Recent::new(ROLES_KEPT, ROLES_KEPT));

/// Who opens the cell, with their roles; `None` when they left the server.
pub async fn opening(guild_id: &str, user_id: &str) -> Result<Arc<Option<Member>>, DiscordError> {
    let key = format!("{guild_id}:{user_id}");
    OPENING
        .get(&key, false, server::ask_member(guild_id, user_id))
        .await
}

/// The members of the server who hold one of the `roles`.
pub async fn role_holders(guild_id: &str, roles: &[String]) -> Result<Arc<Holders>, DiscordError> {
    let key = format!("{guild_id}:{}", roles.join(","));
    let ask = async {
        let members = server::ask_members(guild_id).await?;
        let holders: Holders = members
            .iter()
            .filter(|member| roles.iter().any(|role| member.has_role(role)))
            .map(|member| (member.id().to_owned(), member.shown_name().to_owned()))
            .collect();
        Ok::<_, DiscordError>(holders)
    };
    HOLDERS.get(&key, false, ask).await
}
