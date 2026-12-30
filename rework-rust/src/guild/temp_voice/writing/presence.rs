//! Writing as long as one is in voice. Discord has no such permission: a rule by name is
//! written as each member enters, and taken back as they leave. Those with an exception of
//! their own are left alone by all of this.
use std::collections::HashSet;

use super::{Origin, WriteMode, writes};
use crate::{
    open::TempChannel,
    rights::{ALL_OF_TRUST, ChannelRules},
};
use base_discord::{
    rights::permissions::{CONNECT, SEND_MESSAGES},
    server_content::channel_rules::RuleChange,
};

/// What being there gives, and nothing else: trusting always lets enter too.
pub const WRITES_WHILE_PRESENT: RuleChange = RuleChange {
    allow: SEND_MESSAGES,
    deny: 0,
    unset: 0,
};

/// Taken back, not denied: a denial would outlive the mode.
pub const WRITES_NO_MORE: RuleChange = RuleChange {
    allow: 0,
    deny: 0,
    unset: SEND_MESSAGES,
};

/// Someone enters: where their writing comes from when [`WRITES_WHILE_PRESENT`] is to be
/// written, `None` when nothing is. What their rule says decides, not where it comes from:
/// someone trusted while the chat was closed doesn't write yet.
pub fn entered(
    channel: &TempChannel,
    rules: &ChannelRules,
    mode: WriteMode,
    member_id: &str,
) -> Option<Origin> {
    let is_due = mode == WriteMode::InVoice
        && !channel.write_exceptions.contains_key(member_id)
        && writes(rules.of(member_id)) != Some(true);
    is_due.then(|| channel.origins.of(member_id).unwrap_or(Origin::Presence))
}

/// What to do of where a right came from, [`WRITES_NO_MORE`] once written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    Forget,
    /// Still trusted: they may enter again.
    Keep,
}

/// Someone leaves: `None` when their rule stays as it is.
pub fn left(channel: &TempChannel, mode: WriteMode, member_id: &str) -> Option<Leaving> {
    if channel.write_exceptions.contains_key(member_id) {
        return None;
    }
    match channel.origins.of(member_id)? {
        Origin::Trust => (mode == WriteMode::InVoice).then_some(Leaving::Keep),
        // Outside that mode, it is what a former one left behind.
        Origin::Presence => Some(Leaving::Forget),
    }
}

/// Someone is no longer trusted: the change to their rule when they are still in voice in a
/// channel where that lets them write, `None` when the whole rule goes. They keep the
/// writing, and lose all the rest trusting gave.
// The TypeScript bot left them the entrance: they came back in a locked channel for good.
pub fn no_longer_trusted(mode: WriteMode, is_present: bool) -> Option<RuleChange> {
    (mode == WriteMode::InVoice && is_present).then_some(RuleChange {
        unset: ALL_OF_TRUST & !SEND_MESSAGES,
        ..WRITES_WHILE_PRESENT
    })
}

/// What the bot finds to put right in a channel when it starts.
#[derive(Default)]
pub struct Repair {
    /// They write for having been there, and aren't any more.
    pub to_take_back: Vec<String>,
    /// They write for being there: only to be remembered.
    pub to_mark: Vec<String>,
    /// They came while the bot was away. The owner may write already: to be remembered
    /// then, not written again.
    pub to_write: Vec<String>,
}

/// Only the shape of the rules is left after a start. It is sure one way: nothing but being
/// there allows writing without allowing to enter.
pub fn repair(
    channel: &TempChannel,
    rules: &ChannelRules,
    mode: WriteMode,
    present: &HashSet<String>,
) -> Repair {
    let is_apart = |id: &str| channel.write_exceptions.contains_key(id);
    let guests = rules.about_guests(&channel.owner_id);
    let writing: Vec<_> = guests
        .filter(|rule| rule.allow & SEND_MESSAGES != 0 && !is_apart(&rule.id))
        .collect();
    let by_presence = writing.iter().filter(|rule| rule.allow & CONNECT == 0);
    let by_presence = by_presence.map(|rule| rule.id.clone());
    if mode != WriteMode::InVoice {
        return Repair {
            to_take_back: by_presence.collect(),
            ..Repair::default()
        };
    }
    let (to_mark, to_take_back) = by_presence.partition(|id| present.contains(id));
    let to_write = present
        .iter()
        .filter(|id| !is_apart(id) && !writing.iter().any(|rule| rule.id == **id));
    Repair {
        to_take_back,
        to_mark,
        to_write: to_write.cloned().collect(),
    }
}
