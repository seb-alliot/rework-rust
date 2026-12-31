//! What a channel said of each permission before it was closed, as both bots keep it:
//! `{ "SendMessages": "neutral" }`.
use std::collections::BTreeMap;

use runique::prelude::*;

use base_discord::{
    rights::permissions::{
        ADD_REACTIONS, CONNECT, CREATE_PRIVATE_THREADS, CREATE_PUBLIC_THREADS, SEND_MESSAGES,
        SEND_MESSAGES_IN_THREADS, SPEAK,
    },
    server_content::channel_rules::RuleChange,
};

/// All that closing a channel may take.
pub const NAMES: [(&str, u128); 7] = [
    ("SendMessages", SEND_MESSAGES),
    ("SendMessagesInThreads", SEND_MESSAGES_IN_THREADS),
    ("CreatePublicThreads", CREATE_PUBLIC_THREADS),
    ("CreatePrivateThreads", CREATE_PRIVATE_THREADS),
    ("AddReactions", ADD_REACTIONS),
    ("Connect", CONNECT),
    ("Speak", SPEAK),
];

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum State {
    Allow,
    Deny,
    Neutral,
}

#[derive(Deserialize, Serialize)]
pub struct Before(BTreeMap<String, State>);

impl Before {
    /// What a rule that allows and denies this says of the permissions `taken`.
    pub fn of((allowed, denied): (u128, u128), taken: u128) -> Self {
        let taken = NAMES.iter().filter(|(_, bit)| taken & bit != 0);
        let states = taken.map(|(name, bit)| {
            let state = if allowed & bit != 0 {
                State::Allow
            } else if denied & bit != 0 {
                State::Deny
            } else {
                State::Neutral
            };
            ((*name).to_string(), state)
        });
        Self(states.collect())
    }

    /// What gives the rule back what it said.
    pub fn restoring(&self) -> RuleChange {
        let mut change = RuleChange::default();
        for (name, bit) in NAMES {
            match self.0.get(name) {
                Some(State::Allow) => change.allow |= bit,
                Some(State::Deny) => change.deny |= bit,
                Some(State::Neutral) => change.unset |= bit,
                None => {}
            }
        }
        change
    }
}
