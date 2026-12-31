//! What is written in a channel goes to the others of its bridges
//! (`apps/bot/src/services/features/channelLinkService.ts`).
mod carried;
mod copies;
mod destinations;
mod emojis;
pub mod messages;
mod original;
pub mod pins;
mod polls;
pub mod reactions;
mod sending;
pub mod threads;
pub mod typing;
mod webhooks;

use runique::prelude::AEngine;

use discord_shared::checks::failures::Failed;
use guild_channels::bridges::channel_links::kept_bridges::{self, KeptBridge};

/// The bridges of the server that have the channel, and relay what `relays` tells.
async fn bridges_of(
    engine: &AEngine,
    (guild_id, channel_id): (&str, &str),
    relays: impl Fn(&KeptBridge) -> bool,
) -> Result<Vec<KeptBridge>, Failed> {
    let all = kept_bridges::of_server(engine, guild_id).await?;
    let has_channel =
        |bridge: &&KeptBridge| bridge.ends.iter().any(|end| end.channel_id == channel_id);
    let wanted = all.iter().filter(has_channel);
    Ok(wanted.filter(|bridge| relays(bridge)).cloned().collect())
}
