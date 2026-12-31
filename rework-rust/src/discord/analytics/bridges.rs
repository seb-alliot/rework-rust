//! The traffic of the bridges between channels, which `discord_channel_links` relays:
//! numbers alone, never who wrote.
use runique::prelude::*;

use crate::{
    consent,
    waiting::{self, BridgeDay, Moment},
};

/// What became of a message.
#[derive(Clone, Copy)]
pub enum Relayed {
    /// It left the channel for at least one other.
    Sent,
    /// A copy came to the channel.
    Received,
    /// A copy never got there.
    Lost,
}

/// Counts it for the channel, when the server the bridge belongs to lets it.
pub async fn count_relayed(
    engine: &AEngine,
    (bridge_id, owner_guild_id): (&str, &str),
    (guild_id, channel_id): (&str, &str),
    relayed: Relayed,
) {
    if !consent::is_given(engine, owner_guild_id).await {
        return;
    }
    let one = match relayed {
        Relayed::Sent => BridgeDay {
            sent: 1,
            ..BridgeDay::default()
        },
        Relayed::Received => BridgeDay {
            received: 1,
            ..BridgeDay::default()
        },
        Relayed::Lost => BridgeDay {
            failed: 1,
            ..BridgeDay::default()
        },
    };
    waiting::count(engine, |waiting| {
        *waiting.bridge_day(bridge_id, (guild_id, channel_id), Moment::now()) += one;
    });
}
