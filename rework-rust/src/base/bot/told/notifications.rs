//! The private messages of the notifications: the bot sends them on Discord.
use runique::prelude::{Duration, Serialize};

const LONGEST_WAIT: Duration = Duration::from_secs(10);

/// Sends a notification to a member in a private message.
pub async fn deliver(sent: &(impl Serialize + ?Sized)) -> Result<(), String> {
    super::send_to_bot_and_wait("notifications/deliver", sent, LONGEST_WAIT)
        .await
        .map(|_| ())
}
