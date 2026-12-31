//! Giving a counter its name. Discord allows two names in ten minutes for each channel, and
//! holds the third back: it then comes later, and neither the next counters nor the other
//! servers wait for it.
use runique::prelude::tracing;

use base_discord::{
    DiscordError,
    server_content::{
        channels,
        server::{Server, kind},
    },
};
use discord_shared::sending::brief_wait::briefly;
use guild_core::provisioning::UnderWay;

const NO_REASON: &str = "";

/// The channel of a counter, as it is on Discord.
pub struct Shown {
    guild_id: String,
    channel_id: String,
    name: String,
}

impl Shown {
    /// `None` when it is gone, or neither a voice channel nor a category.
    pub async fn find(server: &Server, channel_id: &str) -> Result<Option<Self>, DiscordError> {
        if let Some(channel) = server.channel(channel_id) {
            let shown = Self {
                guild_id: server.id().to_string(),
                channel_id: channel_id.to_string(),
                name: channel.name.clone(),
            };
            return Ok(is_counter(channel.kind).then_some(shown));
        }
        // Made a moment ago, it isn't in what is kept of the server.
        Self::read(server.id(), channel_id).await
    }

    async fn read(guild_id: &str, channel_id: &str) -> Result<Option<Self>, DiscordError> {
        let found = channels::read(channel_id).await?;
        let found = found.filter(|channel| {
            channel.guild_id.as_deref() == Some(guild_id) && is_counter(channel.kind)
        });
        Ok(found.map(|channel| Self {
            guild_id: guild_id.to_string(),
            channel_id: channel.id,
            name: channel.name,
        }))
    }

    /// Nothing is sent when it has that name already, or while another name is on its way.
    pub async fn rename(self, name: &str) -> Result<(), DiscordError> {
        if self.name == name {
            return Ok(());
        }
        let turn = UnderWay::start(&format!("stat-channel:{}", self.channel_id));
        let Some(turn) = turn else {
            return Ok(());
        };
        // The server is kept a few seconds: the last name may be missing from it, and
        // sending it again would use up one of the two.
        let now = Self::read(&self.guild_id, &self.channel_id).await?;
        let Some(now) = now.filter(|now| now.name != name) else {
            return Ok(());
        };
        let name = name.to_string();
        briefly(async move {
            // Held until Discord has answered, however long nobody waits any more.
            let _turn = turn;
            let Self {
                guild_id,
                channel_id,
                ..
            } = now;
            let renamed = channels::rename(&channel_id, &name, NO_REASON).await;
            renamed.inspect_err(|error| {
                tracing::warn!(%error, guild_id, channel_id, name, "salon compteur non renommé");
            })
        })
        .await;
        Ok(())
    }
}

fn is_counter(channel_kind: u8) -> bool {
    matches!(channel_kind, kind::VOICE | kind::CATEGORY)
}
