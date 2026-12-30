//! What a temporary channel allows and denies, and to whom.
mod creation;
mod entrance;
mod owner;
mod rules;
mod visibility;

pub use self::{
    creation::{needed_of_bot, rules_at_birth},
    entrance::{BANNED, LOCKED, may_be_reserved_for, opens_everything, reopened, trusted},
    owner::{Transfer, handed_over, owner_rule, owner_when_locked, writing_of_owner},
    rules::{ChannelRules, Rule, Said, change_to, from_category, said_of},
    visibility::{SeenChange, Visibility, visibility_changes},
};
pub(crate) use self::{
    entrance::ALL_OF_TRUST,
    rules::{followed_by, silent_on},
};
