//! The members the audit looks at: all of them, or only the bots.
use runique::prelude::*;

use base_discord::{
    requests::a_few_at_once,
    server_content::server::{self, Member, Role, Server},
};

/// Whose roles the audit knows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Members {
    All,
    /// Only the bots, asked one by one.
    Bots(Why),
}

/// Why the members were not all read.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Why {
    NotAsked,
    TooMany,
    Refused,
}

/// The members `wanted`; the bots alone when Discord refuses to list everybody.
pub(super) async fn members_of(server: &Server, wanted: Members) -> (Vec<Member>, Members) {
    let known = if wanted == Members::All {
        match server::ask_members(server.id()).await {
            Ok(members) => return (members, Members::All),
            Err(error) => {
                let guild_id = server.id();
                tracing::warn!(%error, guild_id, "membres illisibles, audit sans eux");
                Members::Bots(Why::Refused)
            }
        }
    } else {
        wanted
    };
    (bots_of(server).await, known)
}

/// The bots that have a role of their own: the others were given no permission when they
/// joined.
async fn bots_of(server: &Server) -> Vec<Member> {
    const AT_ONCE: usize = 5;

    let ids: HashSet<&str> = server.roles.iter().filter_map(Role::bot_id).collect();
    let work = ids.into_iter().map(|bot_id| {
        let (guild_id, bot_id) = (server.id().to_string(), bot_id.to_string());
        async move {
            let bot = server::ask_member(&guild_id, &bot_id).await;
            bot.inspect_err(|error| tracing::debug!(%error, bot_id, "bot illisible"))
                .ok()
                .flatten()
        }
    });
    let bots = a_few_at_once(AT_ONCE, work.collect()).await;
    bots.into_iter().flatten().collect()
}
