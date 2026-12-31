//! What the author of a workflow must be able to do themselves: the bot stands far above the
//! staff, and « when I react, give me the role Admin » would raise whoever writes it. A role
//! that comes from the trigger is only known, and checked, during a run.
// Bot: workflow/actorRights.ts; api/shared/workflowActorGuard.ts.
use runique::{
    prelude::StatusCode,
    translation::{t, tf},
};

use super::chosen::{Chosen, wired_to};
use crate::graph::{Graph, Node};
use base_discord::{
    rights::permissions::{
        BAN_MEMBERS, KICK_MEMBERS, MANAGE_CHANNELS, MANAGE_ROLES, MODERATE_MEMBERS,
    },
    server_content::server,
};
use base_web::response::Failure;
use guild_core::{access::InGuild, role_grants::check_may_give};

/// The permissions some actions ask for, with the key of their name.
const NEEDED: [(u128, &str, &[&str]); 5] = [
    (
        KICK_MEMBERS,
        "bot.y1_audit_perm_kick_members",
        &["KickMember"],
    ),
    (BAN_MEMBERS, "bot.y1_audit_perm_ban_members", &["BanMember"]),
    (
        MODERATE_MEMBERS,
        "api.home_fault_timeout_members",
        &["TimeoutMember"],
    ),
    (
        MANAGE_CHANNELS,
        "bot.y1_audit_perm_manage_channels",
        &["LockChannel", "UnlockChannel", "SetSlowmode"],
    ),
    (
        MANAGE_ROLES,
        "bot.y1_audit_perm_manage_roles",
        &["LockChannel", "UnlockChannel"],
    ),
];

/// Refuses a graph that does what `member` couldn't do by hand.
pub async fn check(member: &InGuild, graph: &Graph) -> Result<(), Failure> {
    check_may_give(member, &roles_handled(graph)).await?;

    let is_there = |kinds: &[&str]| {
        let mut nodes = graph.nodes.iter();
        nodes.any(|node| kinds.contains(&node.kind.as_str()))
    };
    let needed: Vec<_> = NEEDED
        .iter()
        .filter(|(.., kinds)| is_there(kinds))
        .collect();
    if needed.is_empty() {
        return Ok(());
    }
    let guild_id = member.guild_id.as_str();
    let server = server::server(guild_id).await?;
    let author = server::member(guild_id, &member.session.user_id).await?;
    let (Some(server), Some(author)) = (&*server, &*author) else {
        return Err(refused(&t("api.role_grant_unknown_member")));
    };
    let missing: Vec<_> = needed
        .into_iter()
        .filter(|(permission, ..)| !server.grants(author, *permission))
        .map(|(_, name, _)| t(name))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let missing = missing.join(", ");
    Err(refused(&tf("api.workflow_rights_missing", &[&missing])))
}

/// The roles chosen in the actions that give or take one.
fn roles_handled(graph: &Graph) -> Vec<&str> {
    let handles_role = |node: &&Node| {
        matches!(
            node.kind.as_str(),
            "AddRole" | "RemoveRole" | "AddTemporaryRole"
        )
    };
    let actions = graph.nodes.iter().filter(handles_role);
    let wired = actions.flat_map(|node| wired_to(graph, &node.id));
    let roles = wired.filter_map(|(_, chosen)| match chosen {
        Chosen::Role(id) => Some(id),
        Chosen::Channel(_) => None,
    });
    roles.collect()
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::FORBIDDEN, why)
}
