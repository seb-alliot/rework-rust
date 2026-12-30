//! The rules a channel is born with.
use super::{entrance::BANNED, rules::Rule};
use crate::generators::{Policy, TextChat};
use base_discord::{
    rights::permissions::{
        CONNECT, MANAGE_CHANNELS, MANAGE_ROLES, MOVE_MEMBERS, READ_MESSAGE_HISTORY, SEND_MESSAGES,
        SPEAK, VIEW_CHANNEL,
    },
    server_content::channel_rules::NewRule,
};

/// Whether something would take their writing from the owner. Elsewhere they are given
/// nothing by name: they would be the only one to write where the category lets nobody.
fn owner_writes_apart(policy: &Policy) -> bool {
    match policy.text_chat {
        TextChat::Locked => true,
        TextChat::Inherited | TextChat::Open => policy.is_locked,
        TextChat::InVoice | TextChat::Nobody => false,
    }
}

fn permissions_of_owner(policy: &Policy) -> impl Iterator<Item = u128> {
    let writing = owner_writes_apart(policy).then_some(SEND_MESSAGES);
    let powers = policy.owner_powers.iter().map(|power| power.permission());
    [VIEW_CHANNEL, CONNECT, SPEAK]
        .into_iter()
        .chain(writing)
        .chain([READ_MESSAGE_HISTORY])
        .chain(powers)
}

/// What the bot must hold to open a channel, each once: Discord refuses a rule about a
/// permission the bot doesn't have, and a channel with rules without `MANAGE_ROLES`.
pub fn needed_of_bot(policy: &Policy) -> Vec<u128> {
    let writes_a_rule_on_chat =
        policy.text_chat != TextChat::Inherited || !policy.roles_let_in.is_empty();
    let chat = writes_a_rule_on_chat.then_some(SEND_MESSAGES);
    let all = [MANAGE_CHANNELS, MOVE_MEMBERS, MANAGE_ROLES].into_iter();
    let mut needed = Vec::new();
    for permission in all.chain(permissions_of_owner(policy)).chain(chat) {
        if !needed.contains(&permission) {
            needed.push(permission);
        }
    }
    needed
}

/// The rule about `id`, added when there is none yet.
fn rule_about<'a>(rules: &'a mut Vec<Rule>, id: &str, is_about_role: bool) -> &'a mut Rule {
    let at = rules.iter().position(|rule| rule.id == id);
    let at = at.unwrap_or_else(|| {
        rules.push(Rule {
            id: id.to_string(),
            is_about_role,
            allow: 0,
            deny: 0,
        });
        rules.len() - 1
    });
    &mut rules[at]
}

/// The rules of a new channel: those of its category, `inherited`, on which the policy is
/// laid permission by permission. Replacing a whole rule would open to everyone the only
/// channel without the checks of the others. What the category denies someone by name stays
/// denied; what it denies `@everyone` doesn't hold the owner back.
///
/// `banned` are the members the owner always keeps out: they never see the channel, even
/// for a moment.
pub fn rules_at_birth(
    guild_id: &str,
    owner_id: &str,
    inherited: Vec<Rule>,
    policy: &Policy,
    banned: &[String],
) -> Vec<NewRule> {
    let mut rules = inherited;

    let owner = rule_about(&mut rules, owner_id, false);
    let granted = permissions_of_owner(policy).fold(0, |all, one| all | one);
    owner.allow |= granted & !owner.deny;

    let mut granted = VIEW_CHANNEL | CONNECT | SPEAK | READ_MESSAGE_HISTORY;
    if policy.text_chat != TextChat::Nobody {
        granted |= SEND_MESSAGES;
    }
    for role_id in &policy.roles_let_in {
        let role = rule_about(&mut rules, role_id, true);
        role.allow |= granted & !role.deny;
    }

    // An open chat is a choice: it is open even against the category.
    let is_open = policy.text_chat == TextChat::Open;
    let allowed = if is_open { SEND_MESSAGES } else { 0 };
    let mut denied = 0;
    if policy.is_locked {
        denied |= CONNECT;
    }
    if !is_open && (policy.is_locked || policy.text_chat != TextChat::Inherited) {
        denied |= SEND_MESSAGES;
    }
    if allowed | denied != 0 {
        let everyone = rule_about(&mut rules, guild_id, true);
        everyone.allow = (everyone.allow & !denied) | allowed;
        everyone.deny = (everyone.deny & !allowed) | denied;
    }

    for id in banned {
        let member = rule_about(&mut rules, id, false);
        (member.allow, member.deny) = (0, BANNED.deny);
    }
    // Discord keeps and shows a rule that says nothing.
    rules
        .iter()
        .filter(|rule| rule.allow | rule.deny != 0)
        .map(|rule| NewRule::new(rule.target(), rule.allow, rule.deny))
        .collect()
}
