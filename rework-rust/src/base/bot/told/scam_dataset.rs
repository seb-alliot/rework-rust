//! The known scams, which the TypeScript bot alone adds to: it reads the text of the
//! pictures.
use runique::prelude::{Duration, Serialize};

/// Several pictures are downloaded and read one after the other. The member who sent them
/// waits for their sanction meanwhile.
const LONGEST_WAIT: Duration = Duration::from_secs(20);

/// Adds what somebody sent in the trap of a server: `guildId`, `userId`, `content` and
/// `images`, each with its `url` and its `name`.
pub async fn record(sent: &(impl Serialize + ?Sized)) -> Result<(), String> {
    super::send_to_bot_and_wait("automod/scam-sample", sent, LONGEST_WAIT).await?;
    Ok(())
}
