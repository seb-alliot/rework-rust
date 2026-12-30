//! The channel a thread was opened in: Discord doesn't say it with a reaction nor a message.
use std::sync::LazyLock;

use runique::prelude::Duration;

use base_discord::{DiscordError, requests::recent::Recent, server_content::channels};

/// A thread never changes channel.
const KEPT: Duration = Duration::from_secs(3600);

static PARENTS: LazyLock<Recent<Option<String>>> = LazyLock::new(|| Recent::new(KEPT, KEPT));

/// `None` for what isn't a thread.
pub async fn parent_of(channel_id: &str) -> Result<Option<String>, DiscordError> {
    let parent = PARENTS.get(channel_id, false, ask(channel_id)).await?;
    Ok((*parent).clone())
}

async fn ask(channel_id: &str) -> Result<Option<String>, DiscordError> {
    // A channel hidden for now isn't one without a parent: that would be kept.
    let found = channels::read(channel_id).await?;
    let found = found.ok_or(DiscordError::Refused(404))?;
    let is_thread = found.is_thread();
    Ok(found.parent_id.filter(|_| is_thread))
}
