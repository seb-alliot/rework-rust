//! Channels following an announcement channel of another server: Discord copies
//! there what is published in it.
use reqwest::Method;
use runique::prelude::{Deserialize, serde_json::json};

use crate::{
    DiscordError,
    requests::{
        api::{as_bot, change, remove},
        checked_id,
    },
};

/// The kind of webhook Discord makes for a followed channel.
const FOLLOWER: u8 = 2;

#[derive(Deserialize)]
struct Webhook {
    id: String,
    #[serde(rename = "type")]
    kind: u8,
    source_channel: Option<Source>,
}

#[derive(Deserialize)]
struct Source {
    id: String,
}

impl Webhook {
    fn follows(&self, source_id: &str) -> bool {
        self.kind == FOLLOWER
            && self
                .source_channel
                .as_ref()
                .is_some_and(|source| source.id == source_id)
    }
}

async fn webhooks_of(channel_id: &str) -> Result<Vec<Webhook>, DiscordError> {
    let channel_id = checked_id(channel_id)?;
    as_bot(&format!("/channels/{channel_id}/webhooks")).await
}

/// Makes `channel_id` follow `source_id`, unless it does already.
pub async fn follow(channel_id: &str, source_id: &str, reason: &str) -> Result<(), DiscordError> {
    let webhooks = webhooks_of(channel_id).await?;
    if webhooks.iter().any(|webhook| webhook.follows(source_id)) {
        return Ok(());
    }
    let target = json!({ "webhook_channel_id": channel_id });
    let path = format!("/channels/{}/followers", checked_id(source_id)?);
    change(Method::POST, &path, &target, reason).await?;
    Ok(())
}

/// Makes `channel_id` stop following the channels `source_ids`. A deleted channel
/// follows nothing anymore.
pub async fn unfollow(
    channel_id: &str,
    source_ids: &[&str],
    reason: &str,
) -> Result<(), DiscordError> {
    let webhooks = match webhooks_of(channel_id).await {
        Err(DiscordError::Refused(404)) => return Ok(()),
        webhooks => webhooks?,
    };
    for webhook in webhooks {
        if !source_ids
            .iter()
            .any(|source_id| webhook.follows(source_id))
        {
            continue;
        }
        match remove(&format!("/webhooks/{}", webhook.id), reason).await {
            // Removed by someone else meanwhile.
            Ok(()) | Err(DiscordError::Refused(404)) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}
