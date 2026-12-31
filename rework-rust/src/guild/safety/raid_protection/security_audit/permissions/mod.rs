//! Who can do what: everybody, the roles, the channels, the administrators.
mod channels_and_admins;
mod roles;

use super::{
    reading::Read,
    report::{Category, Entity, Report},
};
use base_discord::{
    rights::permissions::{
        ADMINISTRATOR, BAN_MEMBERS, KICK_MEMBERS, MANAGE_CHANNELS, MANAGE_EVENTS,
        MANAGE_EXPRESSIONS, MANAGE_GUILD, MANAGE_MESSAGES, MANAGE_ROLES, MANAGE_THREADS,
        MANAGE_WEBHOOKS, MENTION_EVERYONE, MODERATE_MEMBERS, MOVE_MEMBERS,
    },
    server_content::server::Role,
};
use channels_and_admins::{check_admins, check_bot_place, check_channels};
use roles::{check_admin_roles, check_everyone, check_mentionable, check_unused};

pub use channels_and_admins::MOST_MEMBERS;

/// The permissions that harm in the wrong hands, their text, and whether they
/// may destroy the server.
pub(super) const DANGEROUS: [(u128, &str, bool); 14] = [
    (ADMINISTRATOR, "perm_administrator", true),
    (MANAGE_GUILD, "perm_manage_guild", true),
    (MANAGE_ROLES, "perm_manage_roles", true),
    (MANAGE_CHANNELS, "perm_manage_channels", true),
    (MANAGE_WEBHOOKS, "perm_manage_webhooks", true),
    (MANAGE_EXPRESSIONS, "perm_manage_expressions", false),
    (BAN_MEMBERS, "perm_ban_members", true),
    (KICK_MEMBERS, "perm_kick_members", true),
    (MODERATE_MEMBERS, "perm_moderate_members", false),
    (MANAGE_MESSAGES, "perm_manage_messages", false),
    (MANAGE_THREADS, "perm_manage_threads", false),
    (MENTION_EVERYONE, "perm_mention_everyone", false),
    (MANAGE_EVENTS, "perm_manage_events", false),
    (MOVE_MEMBERS, "perm_move_members", false),
];

const PERMISSIONS: Category = Category::Permissions;

/// The most entities a finding about people or a long list of roles shows.
const MOST_ENTITIES: usize = 10;

/// The most names in a text, for roles, then for members and for channels.
const MOST_ROLES: usize = 6;

/// Whether the role alone could destroy the server.
fn is_critical(role: &Role) -> bool {
    DANGEROUS
        .iter()
        .any(|&(flag, _, critical)| critical && role.grants(flag))
}

fn entities<'a>(roles: impl IntoIterator<Item = &'a Role>) -> Vec<Entity> {
    roles
        .into_iter()
        .map(|role| Entity::new("role", &role.id, &role.name))
        .collect()
}

fn names<'a>(roles: &[&'a Role]) -> impl Iterator<Item = &'a str> {
    roles.iter().map(|role| role.name.as_str())
}

/// How many members hold one of the `roles`.
fn holders(read: &Read, roles: &[&Role]) -> usize {
    read.members
        .iter()
        .filter(|member| roles.iter().any(|role| member.has_role(&role.id)))
        .count()
}

pub fn check(read: &Read, report: &mut Report) {
    check_everyone(read, report);
    check_admin_roles(read, report);
    check_mentionable(read, report);
    check_unused(read, report);
    check_channels(read, report);
    check_bot_place(read, report);
    check_admins(read, report);
}
