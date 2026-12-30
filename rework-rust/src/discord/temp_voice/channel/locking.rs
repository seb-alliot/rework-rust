//! Closing a channel to `@everyone`, and opening it again.
use base_discord::{DiscordError, requests::changes::Target, rights::permissions::SEND_MESSAGES};
use guild_temp_voice::{
    open::{self, TempChannel},
    rights::{LOCKED, from_category, owner_when_locked, reopened},
};

use super::{OnDiscord, bot::let_bot_write, staff::keep_staff_in};
use crate::{around::Around, writing};

/// The lock, for all that closes a channel. The owner goes first: refused in between, they
/// would be silent at home. `acting_id` is who asked for it, if anyone.
pub async fn lock(
    around: &Around,
    channel: &mut OnDiscord,
    open: &TempChannel,
    acting_id: Option<&str>,
) -> Result<(), DiscordError> {
    let in_category = channel.in_category(&open.owner_id);
    if let Some(change) = owner_when_locked(open.write_mode, in_category) {
        channel
            .write(Target::Member(&open.owner_id), change)
            .await?;
    }
    keep_staff_in(around, channel, &open.owner_id, acting_id).await;
    let everyone = Target::Role(&around.guild_id);
    channel.write(everyone, LOCKED).await?;
    let_bot_write(around, channel).await;
    Ok(())
}

/// Gives the entrance back to the category, and the writing to the mode of the channel.
pub async fn unlock(
    around: &Around,
    channel: &mut OnDiscord,
    open: &TempChannel,
) -> Result<(), DiscordError> {
    open::change(&channel.id, |open| open.is_reserved_for_members = false);
    let change = reopened(open.write_mode, channel.everyone_in_category());
    let everyone = Target::Role(&around.guild_id);
    channel.write(everyone, change).await?;
    if let Some(mode) = open.write_mode {
        return writing::give_back_to(mode, channel, open).await;
    }
    let in_category = channel.in_category(&open.owner_id);
    let change = from_category(SEND_MESSAGES, in_category);
    channel.write(Target::Member(&open.owner_id), change).await
}
