//! Letting someone in by name. The category has the last word: nobody is given what it
//! denies them.
use base_discord::{
    DiscordError,
    requests::changes::Target,
    server_content::{
        channel_rules::RuleChange,
        server::{Member, Role},
    },
};
use guild_temp_voice::{
    open::{self, TempChannel},
    rights::trusted,
    writing::{Origin, given_to_trusted},
};

use super::{
    OnDiscord,
    held::{held, held_by_role},
};
use crate::around::Around;

/// What the category lets a member have, `None` for nothing.
pub fn offered_to_member(
    around: &Around,
    channel: &OnDiscord,
    member: &Member,
) -> Option<RuleChange> {
    if channel.has_lost_category {
        return None;
    }
    let category = channel.category.as_ref();
    trusted(category.map(|category| held(around.server(), member, &category.rules)))
}

/// The same for a role.
pub fn offered_to_role(around: &Around, channel: &OnDiscord, role: &Role) -> Option<RuleChange> {
    if channel.has_lost_category {
        return None;
    }
    let category = channel.category.as_ref();
    trusted(category.map(|category| held_by_role(around.server(), role, &category.rules)))
}

/// Lets the member in with what they are `offered`; their writing follows the channel.
pub async fn let_in(
    channel: &mut OnDiscord,
    open: &TempChannel,
    member_id: &str,
    offered: RuleChange,
) -> Result<(), DiscordError> {
    let given = given_to_trusted(offered, open, member_id);
    channel.write(Target::Member(member_id), given).await?;
    // Remembered as such: leaving the voice channel would take the right back otherwise.
    open::change(&channel.id, |open| {
        open.origins.mark(member_id, Origin::Trust);
    });
    Ok(())
}
