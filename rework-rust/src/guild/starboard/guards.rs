//! What keeps a message off the starboard, whatever its votes.
use runique::chrono::TimeDelta;

use super::kept_settings::KeptSettings;
use base_database::db::now;
use base_discord::{
    DiscordError,
    requests::messages::Posted,
    server_content::{
        channel_details::{self, ChannelDetails},
        server::kind,
    },
};
use base_writing::format::created_at_of_id;

/// Whether the settings forbid the message to be shown. Its age only counts before it is:
/// `was_shown`.
pub(super) async fn is_kept_off(
    guild_id: &str,
    settings: &KeptSettings,
    message: &Posted,
    channel: &ChannelDetails,
    was_shown: bool,
) -> Result<bool, DiscordError> {
    if settings.blocked_user_ids.contains(&message.author.id) {
        return Ok(true);
    }
    let oldest = now() - TimeDelta::days(i64::from(settings.max_message_age_days));
    let is_too_old = !was_shown
        && settings.max_message_age_days > 0
        && created_at_of_id(&message.id).is_some_and(|written_at| written_at < oldest);
    if is_too_old {
        return Ok(true);
    }
    // What is for adults never goes where everybody reads.
    if !is_for_adults(guild_id, channel).await? {
        return Ok(false);
    }
    let board = match settings.board_id() {
        Some(board_id) => channel_details::read(guild_id, board_id).await?,
        None => None,
    };
    Ok(match board {
        Some(board) => !is_for_adults(guild_id, &board).await?,
        None => true,
    })
}

/// A thread follows its channel.
async fn is_for_adults(guild_id: &str, channel: &ChannelDetails) -> Result<bool, DiscordError> {
    let Some(parent_id) = parent_of_thread(channel) else {
        return Ok(channel.nsfw);
    };
    let parent = channel_details::read(guild_id, parent_id).await?;
    Ok(parent.is_some_and(|parent| parent.nsfw))
}

/// The channel of a thread, `None` for what isn't one.
pub(super) fn parent_of_thread(channel: &ChannelDetails) -> Option<&str> {
    let is_thread = matches!(
        channel.kind,
        kind::ANNOUNCEMENT_THREAD | kind::PUBLIC_THREAD | kind::PRIVATE_THREAD
    );
    channel.parent_id.as_deref().filter(|_| is_thread)
}
