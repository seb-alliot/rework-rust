//! What someone holds in the end, once the rules of a channel or a category are applied.
use base_discord::{
    rights::permissions::{ADMINISTRATOR, SEND_MESSAGES},
    server_content::server::{Member, Role, Server},
};
use guild_temp_voice::rights::{ChannelRules, Rule};

/// Everything for the owner of the server and its administrators. Without `rules`, what
/// their roles give on the whole server.
pub fn held(server: &Server, member: &Member, rules: &[Rule]) -> u128 {
    if server.is_owner(member) {
        return u128::MAX;
    }
    let roles = server.roles_of(member);
    let given = roles.fold(0, |all, role| all | role.permissions());
    if given & ADMINISTRATOR != 0 {
        return u128::MAX;
    }
    // Those of everyone, then those of the roles together, then the member's own.
    let given = corrected(given, rules, |id| id == server.id());
    let given = corrected(given, rules, |id| member.has_role(id));
    corrected(given, rules, |id| id == member.id())
}

/// The same for a role alone, which has what `@everyone` has too.
pub fn held_by_role(server: &Server, role: &Role, rules: &[Rule]) -> u128 {
    let everyone = server.roles.iter().find(|role| server.is_everyone(role));
    let given = role.permissions() | everyone.map_or(0, |role| role.permissions());
    if given & ADMINISTRATOR != 0 {
        return u128::MAX;
    }
    let given = corrected(given, rules, |id| id == server.id());
    corrected(given, rules, |id| id == role.id)
}

fn corrected(given: u128, rules: &[Rule], is_about: impl Fn(&str) -> bool) -> u128 {
    let rules = rules.iter().filter(|rule| is_about(&rule.id));
    let (allowed, denied) = rules.fold((0, 0), |(allowed, denied), rule| {
        (allowed | rule.allow, denied | rule.deny)
    });
    (given & !denied) | allowed
}

/// Whether `@everyone` writes in the channel, which tells its mode when none is set.
pub fn may_everyone_write(server: &Server, rules: &ChannelRules) -> Option<bool> {
    let everyone = server.roles.iter().find(|role| server.is_everyone(role))?;
    if everyone.grants(ADMINISTRATOR) {
        return Some(true);
    }
    let (allowed, denied) = rules.of_everyone();
    let held = (everyone.permissions() & !denied) | allowed;
    Some(held & SEND_MESSAGES != 0)
}
