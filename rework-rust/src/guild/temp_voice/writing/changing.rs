//! What a change of mode does to the members, besides the rules of the owner and of
//! everyone. Those with an exception of their own keep it.
use std::collections::HashSet;

use super::{WriteMode, writes};
use crate::{open::TempChannel, rights::ChannelRules};
use base_discord::rights::permissions::SEND_MESSAGES;

#[derive(Default)]
pub struct Transition {
    /// To let write because they are there, and to be remembered as such. The owner among
    /// them needs no other rule.
    pub to_write: Vec<String>,
    /// They wrote for being there, which no longer counts.
    pub to_take_back: Vec<String>,
}

/// From the mode the channel has in fact to `next`, `None` for the category. Choosing being
/// in voice again repairs whoever was forgotten.
pub fn change_of_mode(
    channel: &TempChannel,
    rules: &ChannelRules,
    present: &HashSet<String>,
    from: WriteMode,
    next: Option<WriteMode>,
) -> Transition {
    if next == Some(WriteMode::InVoice) {
        // The owner always gets it: only what is remembered silences them as they leave.
        let writes_already =
            |id: &String| *id != channel.owner_id && writes(rules.of(id)) == Some(true);
        let to_write = present
            .iter()
            .filter(|id| !channel.write_exceptions.contains_key(*id) && !writes_already(id));
        return Transition {
            to_write: to_write.cloned().collect(),
            ..Transition::default()
        };
    }
    if from != WriteMode::InVoice {
        return Transition::default();
    }
    Transition {
        to_take_back: channel.origins.present().map(str::to_string).collect(),
        ..Transition::default()
    }
}

/// The members whose own rule lets them write against the new mode: a rule by name wins
/// over that of `@everyone`. Only their writing is to be taken back, they still enter.
pub fn silenced(
    channel: &TempChannel,
    rules: &ChannelRules,
    present: &HashSet<String>,
    next: Option<WriteMode>,
) -> Vec<String> {
    let Some(mode @ (WriteMode::InVoice | WriteMode::OwnerOnly | WriteMode::Nobody)) = next else {
        return Vec::new();
    };
    rules
        .about_guests(&channel.owner_id)
        .filter(|rule| rule.allow & SEND_MESSAGES != 0)
        .map(|rule| &rule.id)
        .filter(|id| !channel.write_exceptions.contains_key(*id))
        .filter(|id| mode != WriteMode::InVoice || !present.contains(*id))
        .cloned()
        .collect()
}
