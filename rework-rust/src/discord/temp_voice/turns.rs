//! One thing at a time on a channel: two changes at once would each write over what the
//! other did. The other channels don't wait.
use runique::prelude::tokio::sync::OwnedMutexGuard;

use discord_shared::turns::wait_for_turn;

/// The turn to change the channel, first come first served, held until it is dropped. Who
/// holds it must not ask for it again: they would wait for themselves.
pub async fn wait_for_channel(channel_id: &str) -> OwnedMutexGuard<()> {
    wait_for_turn(format!("voice:{channel_id}")).await
}

/// The turn to find the channels of a server again. Always asked before that of a channel.
pub(crate) async fn wait_for_server(guild_id: &str) -> OwnedMutexGuard<()> {
    wait_for_turn(format!("voice_server:{guild_id}")).await
}

/// The turn to ask the owner of a channel about its members, one message by member.
pub(crate) async fn wait_for_questions(channel_id: &str) -> OwnedMutexGuard<()> {
    wait_for_turn(format!("voice_questions:{channel_id}")).await
}
