//! The bridges of a server as the bot reads them at every message.
use runique::prelude::*;

use super::{bridge::Bridge, group, linked};
use base_memory::short_memory::ShortMemory;
use base_redis::shared_with_bot::{forget_key, keep, kept_as};
use entities_channels::channel_link_group_member::{ChannelLinkMemberMode, ChannelLinkRelayMode};

/// A change of the dashboard forgets them at once: this only covers what it missed.
const KEPT_SECONDS: u64 = 300;
const FRESH_FOR: Duration = Duration::from_secs(5);

/// Most servers have none: that is kept too.
static KNOWN: LazyLock<ShortMemory<Vec<KeptBridge>>> =
    LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

/// A bridge that is on.
#[derive(Clone, Serialize, Deserialize)]
pub struct KeptBridge {
    pub id: String,
    /// Whose statistics its traffic belongs to.
    pub owner_guild_id: String,
    pub relays_text: bool,
    pub relays_images: bool,
    pub relays_embeds: bool,
    pub relays_reactions: bool,
    pub relays_edits: bool,
    pub relays_deletes: bool,
    pub relays_threads: bool,
    pub relays_polls: bool,
    pub relays_pins: bool,
    /// Its channels that aren't paused.
    pub ends: Vec<KeptEnd>,
}

/// A channel of a bridge.
#[derive(Clone, Serialize, Deserialize)]
pub struct KeptEnd {
    pub guild_id: String,
    pub channel_id: String,
    pub sends: bool,
    pub receives: bool,
    /// Under the name of who wrote; else the bot signs.
    pub is_by_webhook: bool,
}

impl From<linked::Model> for KeptEnd {
    fn from(end: linked::Model) -> Self {
        Self {
            sends: end.mode != ChannelLinkMemberMode::ReceiveOnly,
            receives: end.mode != ChannelLinkMemberMode::SendOnly,
            is_by_webhook: end.relay_mode == ChannelLinkRelayMode::Webhook,
            guild_id: end.guild_id,
            channel_id: end.channel_id,
        }
    }
}

impl KeptBridge {
    fn new(group: group::Model, ends: Vec<KeptEnd>) -> Self {
        Self {
            id: group.id,
            owner_guild_id: group.owner_guild_id,
            relays_text: group.relay_text,
            relays_images: group.relay_images,
            relays_embeds: group.relay_embeds,
            relays_reactions: group.relay_reactions,
            relays_edits: group.relay_edits,
            relays_deletes: group.relay_deletes,
            relays_threads: group.relay_threads,
            relays_polls: group.relay_polls,
            relays_pins: group.relay_pins,
            ends,
        }
    }

    /// The channels that receive what is written in `channel_id`; none when it isn't of
    /// the bridge, or only receives.
    pub fn from_channel(&self, channel_id: &str) -> Vec<&KeptEnd> {
        let sends = |end: &KeptEnd| end.channel_id == channel_id && end.sends;
        if !self.ends.iter().any(sends) {
            return Vec::new();
        }
        let others = self.ends.iter();
        others
            .filter(|end| end.receives && end.channel_id != channel_id)
            .collect()
    }

    /// Whether the bridge writes down which copy is whose: to edit, delete, react and pin.
    pub fn keeps_copies(&self) -> bool {
        self.relays_edits || self.relays_deletes || self.relays_reactions || self.relays_pins
    }
}

fn key_of(guild_id: &str) -> String {
    format!("guild:{guild_id}:channel-links")
}

/// The bridges of a server that are on, up to five seconds late.
pub async fn of_server(engine: &AEngine, guild_id: &str) -> Result<Arc<Vec<KeptBridge>>, DbErr> {
    KNOWN.recent(guild_id, read(engine, guild_id)).await
}

async fn read(engine: &AEngine, guild_id: &str) -> Result<Vec<KeptBridge>, DbErr> {
    let key = key_of(guild_id);
    if let Some(kept) = kept_as::<Vec<KeptBridge>>(engine, &key).await {
        return Ok(kept);
    }
    let bridges: Vec<_> = Bridge::all_of(&engine.db, guild_id)
        .await?
        .into_iter()
        .filter(|bridge| bridge.group.enabled)
        .map(|bridge| {
            let ends = bridge.members.into_iter().filter(|end| end.enabled);
            KeptBridge::new(bridge.group, ends.map(KeptEnd::from).collect())
        })
        .collect();
    keep(engine, &key, &bridges, KEPT_SECONDS).await;
    Ok(bridges)
}

/// Has the bridges of the server read again at its next message.
pub(super) async fn forget(engine: &AEngine, guild_id: &str) {
    forget_key(engine, &key_of(guild_id)).await;
    KNOWN.forget(guild_id);
}
