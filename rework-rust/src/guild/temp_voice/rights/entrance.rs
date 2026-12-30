//! Who enters a channel: locked, reopened, banned from, trusted, reserved.
use std::collections::HashSet;

use super::rules::{Said, from_category, silent_on};
use crate::writing::WriteMode;
use base_discord::{
    rights::permissions::{
        CONNECT, READ_MESSAGE_HISTORY, SEND_MESSAGES, SPEAK, VIEW_CHANNEL, include,
    },
    server_content::channel_rules::RuleChange,
};

/// For `@everyone`, to lock the channel or reserve it.
pub const LOCKED: RuleChange = RuleChange {
    allow: 0,
    deny: CONNECT | SEND_MESSAGES,
    unset: 0,
};

/// For a member. Keeping them from entering alone would let them read and write.
pub const BANNED: RuleChange = RuleChange {
    allow: 0,
    deny: CONNECT | VIEW_CHANNEL | SEND_MESSAGES,
    unset: 0,
};

const TRUSTED: [u128; 5] = [
    VIEW_CHANNEL,
    CONNECT,
    SPEAK,
    SEND_MESSAGES,
    READ_MESSAGE_HISTORY,
];
/// All that trusting someone gives.
pub(crate) const ALL_OF_TRUST: u128 =
    VIEW_CHANNEL | CONNECT | SPEAK | SEND_MESSAGES | READ_MESSAGE_HISTORY;

/// For `@everyone`, when the channel is unlocked or no longer reserved: the category
/// decides again. A mode that is set writes its own rule on the chat right after.
pub fn reopened(mode: Option<WriteMode>, everyone_in_category: Said) -> RuleChange {
    let change = from_category(CONNECT | SEND_MESSAGES, everyone_in_category);
    if mode.is_some() {
        silent_on(SEND_MESSAGES, change)
    } else {
        change
    }
}

/// What trusting a member or a role gives them, no more than the category does; `None`
/// when that is nothing. `in_category` is all they hold there, not what is said of them by
/// name: a closed category often denies `@everyone` and lets a role in. It is `None` for a
/// channel in no category; one whose category can't be found, or someone who can't,
/// is refused before.
pub fn trusted(in_category: Option<u128>) -> Option<RuleChange> {
    let is_given = |one: &u128| in_category.is_none_or(|held| include(held, *one));
    let given = TRUSTED.into_iter().filter(is_given);
    let allow = given.fold(0, |all, one| all | one);
    (allow != 0).then_some(RuleChange {
        allow,
        ..RuleChange::default()
    })
}

/// Whether [`trusted`] gave everything: part of it isn't an access, and is said so.
pub fn opens_everything(given: RuleChange) -> bool {
    given.allow == ALL_OF_TRUST
}

/// Whether the channel can be reserved for the role `chosen`: one of the server, and not
/// `@everyone`, which would open it to all.
pub fn may_be_reserved_for(chosen: &str, guild_id: &str, role_ids: &HashSet<&str>) -> bool {
    chosen != guild_id && role_ids.contains(chosen)
}
