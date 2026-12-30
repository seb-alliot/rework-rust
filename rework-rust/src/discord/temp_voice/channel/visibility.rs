//! Who sees a channel, written on it.
use base_discord::{DiscordError, requests::changes::Target};
use guild_temp_voice::{
    open::TempChannel,
    rights::{Visibility, visibility_changes},
};

use super::{OnDiscord, bot::keep_bot_in, roles_let_in::roles_let_in, staff::keep_staff_in};
use crate::around::Around;

/// Makes the visibility of the channel hold. `acting_id` is who asked for it, if anyone.
pub async fn apply(
    around: &Around,
    channel: &mut OnDiscord,
    open: &TempChannel,
    acting_id: Option<&str>,
) -> Result<(), DiscordError> {
    let visibility = open.visibility_in_fact(&around.generators);
    // Before hiding it: once `@everyone` sees it no more, the bot couldn't write anything.
    if visibility != Visibility::All {
        keep_bot_in(around, channel).await;
    }
    let changes = visibility_changes(
        &channel.rules,
        visibility,
        &open.owner_id,
        &roles_let_in(around, channel, open),
        channel.everyone_in_category(),
    );
    for seen in changes {
        let target = if seen.is_about_role {
            Target::Role(&seen.id)
        } else {
            Target::Member(&seen.id)
        };
        channel.write(target, seen.change).await?;
    }
    if visibility != Visibility::All {
        keep_staff_in(around, channel, &open.owner_id, acting_id).await;
    }
    Ok(())
}

/// To call each time the entrance of `@everyone` changed: a channel whose visibility
/// follows it is hidden or shown with it.
pub async fn follow_access(
    around: &Around,
    channel: &mut OnDiscord,
    open: &TempChannel,
) -> Result<(), DiscordError> {
    if open.visibility_in_fact(&around.generators) != Visibility::FollowsAccess {
        return Ok(());
    }
    apply(around, channel, open, None).await
}
