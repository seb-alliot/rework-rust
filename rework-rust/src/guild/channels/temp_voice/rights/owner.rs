//! What the owner of a channel holds in it, and what goes to the next one.
use super::{
    entrance::ALL_OF_TRUST,
    rules::{Said, change_to, followed_by, from_category, said_of, silent_on, speaks_of},
};
use crate::{generators::OwnerPower, writing::WriteMode};
use base_discord::{rights::permissions::SEND_MESSAGES, server_content::channel_rules::RuleChange};

fn all_powers() -> u128 {
    let powers = OwnerPower::ALL.iter();
    powers.fold(0, |all, power| all | power.permission())
}

/// The owner's writing when the chat closes to the others: without it they would be silent
/// at home, unless the category denies it to them by name.
pub fn writing_of_owner(in_category: Said) -> RuleChange {
    let may_write = said_of(SEND_MESSAGES, in_category) != Some(false);
    change_to(SEND_MESSAGES, Some(may_write))
}

/// The same when the channel is locked or reserved. `None` where the lock changes nothing
/// for them: they write to nobody, or as long as they are in voice.
pub fn owner_when_locked(mode: Option<WriteMode>, in_category: Said) -> Option<RuleChange> {
    let follows_mode = matches!(mode, Some(WriteMode::Nobody | WriteMode::InVoice));
    (!follows_mode).then(|| writing_of_owner(in_category))
}

/// The rule of an owner with `powers`: what the creation gives, except for what the
/// category denies them by name.
pub fn owner_rule(powers: &[OwnerPower], in_category: Said) -> RuleChange {
    let powers = powers.iter().fold(0, |all, power| all | power.permission());
    let (_, denied) = in_category;
    let given = ALL_OF_TRUST | powers;
    let own = RuleChange {
        allow: given & !denied,
        deny: given & denied,
        unset: 0,
    };
    followed_by(from_category(all_powers() & !powers, in_category), own)
}

/// What a transfer looks at.
pub struct Transfer<'a> {
    /// Those the channel gave the former owner.
    pub powers: &'a [OwnerPower],
    /// The mode set on the channel, if any.
    pub mode: Option<WriteMode>,
    /// The one it has in fact, read while the former owner still owns it.
    pub mode_in_fact: WriteMode,
    pub is_locked: bool,
    pub is_former_present: bool,
    pub is_next_present: bool,
    /// Whether the next owner had an exception of their own on writing, which ends.
    pub had_exception: bool,
    pub former_in_category: Said,
    pub next_in_category: Said,
}

/// The rules of the next owner, then of the former one, who is a member like any other
/// again. Who writes depends on the mode of the channel more than on who owns it.
pub fn handed_over(transfer: &Transfer<'_>) -> (RuleChange, RuleChange) {
    let mut next = owner_rule(transfer.powers, transfer.next_in_category);
    let mut former = from_category(ALL_OF_TRUST | all_powers(), transfer.former_in_category);
    let in_fact = transfer.mode_in_fact;
    let without_chat = |change| silent_on(SEND_MESSAGES, change);
    if transfer.mode == Some(WriteMode::Nobody) {
        next = followed_by(next, change_to(SEND_MESSAGES, Some(false)));
    } else if in_fact == WriteMode::InVoice && transfer.is_locked {
        // Being there decides: the former owner keeps writing only if they still are.
        next = without_chat(next);
        if transfer.is_former_present {
            former = without_chat(former);
        }
    } else if in_fact != WriteMode::OwnerOnly
        && !(transfer.is_locked && in_fact != WriteMode::Nobody)
    {
        next = without_chat(next);
        former = without_chat(former);
    }
    if transfer.had_exception && !speaks_of(SEND_MESSAGES, next) {
        let writes = in_fact == WriteMode::InVoice && transfer.is_next_present;
        next = followed_by(next, change_to(SEND_MESSAGES, writes.then_some(true)));
    }
    (next, former)
}
