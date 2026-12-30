//! The writing that comes with something else: being trusted, reserved for, let in.
use super::WriteMode;
use crate::{
    open::TempChannel,
    rights::{Said, change_to, followed_by, silent_on, writing_of_owner},
};
use base_discord::{rights::permissions::SEND_MESSAGES, server_content::channel_rules::RuleChange};

/// What trusting `member_id` changes, `given` being what the category lets them have:
/// their exception decides whether they write, else the mode of the channel.
pub fn given_to_trusted(given: RuleChange, channel: &TempChannel, member_id: &str) -> RuleChange {
    match channel.write_exceptions.get(member_id) {
        Some(writes) => followed_by(given, change_to(SEND_MESSAGES, Some(*writes))),
        None => given_to_role(given, channel.write_mode),
    }
}

/// The same for the role a channel is reserved for: an access doesn't open a chat the mode
/// closes.
pub fn given_to_role(given: RuleChange, mode: Option<WriteMode>) -> RuleChange {
    match mode {
        None | Some(WriteMode::Everyone) => given,
        Some(_) => silent_on(SEND_MESSAGES, given),
    }
}

/// The same for the owner of a channel being reserved.
pub fn owner_kept_in(given: RuleChange, mode: Option<WriteMode>, is_present: bool) -> RuleChange {
    let is_silent = match mode {
        Some(WriteMode::Nobody) => true,
        Some(WriteMode::InVoice) => !is_present,
        None | Some(WriteMode::Everyone | WriteMode::OwnerOnly) => false,
    };
    if is_silent {
        silent_on(SEND_MESSAGES, given)
    } else {
        given
    }
}

impl WriteMode {
    /// The writing of a role let in: as at the creation, it writes in every mode but
    /// nobody, unless the category denies it by name. `mode` is `None` when the category
    /// decides for the others.
    pub fn for_role_let_in(mode: Option<Self>, role_in_category: Said) -> RuleChange {
        if mode == Some(Self::Nobody) {
            change_to(SEND_MESSAGES, Some(false))
        } else {
            writing_of_owner(role_in_category)
        }
    }
}
