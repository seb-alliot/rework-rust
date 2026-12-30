//! The roles the generator of a channel always lets in.
use guild_temp_voice::{generators::policy_of, open::TempChannel};

use super::OnDiscord;
use crate::around::Around;

/// Only those the channel has a rule about: a role added to the generator since, or by
/// another one, gets nothing new.
pub fn roles_let_in(around: &Around, channel: &OnDiscord, open: &TempChannel) -> Vec<String> {
    let policy = policy_of(&around.generators, open.generator_id.as_deref());
    let roles = policy.into_iter().flat_map(|policy| &policy.roles_let_in);
    let roles = roles.filter(|id| **id != around.guild_id && channel.has_rule_about(id));
    roles.cloned().collect()
}
