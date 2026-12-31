//! Where the copy of a message goes.
use runique::{prelude::*, translation::Lang};

use base_discord::server_content::server::{self, Server};
use guild_channels::bridges::channel_links::kept_bridges::KeptEnd;
use guild_core::language::spoken_on;

pub struct Destination {
    server: Arc<Option<Server>>,
    pub guild_id: String,
    /// The channel of the bridge, even for a copy in a thread.
    pub channel_id: String,
    pub thread_id: Option<String>,
    /// Under the name of who wrote; else the bot signs.
    pub is_by_webhook: bool,
    pub lang: Lang,
}

impl Destination {
    /// `None` when the bot sees the server or the channel no more.
    pub async fn at(engine: &AEngine, guild_id: &str, channel_id: &str) -> Option<Self> {
        let server = server::server(guild_id).await.ok()?;
        let channel = (*server).as_ref()?.channel(channel_id)?;
        if !channel.takes_messages() {
            return None;
        }
        Some(Self {
            guild_id: guild_id.to_string(),
            channel_id: channel_id.to_string(),
            thread_id: None,
            is_by_webhook: false,
            lang: spoken_on(&engine.db, guild_id).await,
            server,
        })
    }

    /// The channel of a bridge, or its thread `thread_id`.
    pub async fn of(engine: &AEngine, end: &KeptEnd, thread_id: Option<&str>) -> Option<Self> {
        let channel = Self::at(engine, &end.guild_id, &end.channel_id).await?;
        Some(Self {
            thread_id: thread_id.map(str::to_string),
            is_by_webhook: end.is_by_webhook,
            ..channel
        })
    }

    pub fn server(&self) -> Option<&Server> {
        (*self.server).as_ref()
    }

    /// Where the bot itself writes.
    pub fn written_in(&self) -> &str {
        self.thread_id.as_deref().unwrap_or(&self.channel_id)
    }
}
