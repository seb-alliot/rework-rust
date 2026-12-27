//! What several parts of the page read: the settings of the logs, where they go,
//! and the channels of the server.
use runique::prelude::*;

use super::{MODULE, server_channels::ServerChannels};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use guild_core::features::sections::Sections;
use guild_discord_logs::publication_settings::{self, Places, PublicationSettings};

pub struct Saved {
    /// `None` when they can't be read.
    pub settings: Option<PublicationSettings>,
    pub places: Places,
    pub server: ServerChannels,
}

impl Saved {
    pub fn of(engine: &AEngine, visit: &Visit) -> impl Future<Output = Result<Self, Failure>> {
        Box::pin(async move {
            let (settings, places, server) = tokio::join!(
                settings_of(engine, visit),
                publication_settings::places(&engine.db, visit.guild_id()),
                ServerChannels::ask(visit),
            );
            Ok(Self {
                settings,
                places: places?,
                server,
            })
        })
    }

    /// Where a family goes: its own channel, else that of the server.
    pub fn channel_of(&self, family: &str) -> Option<&str> {
        self.own_channel_of(family).or(self.places.usual.as_deref())
    }

    pub fn own_channel_of(&self, family: &str) -> Option<&str> {
        let channels = &self.settings.as_ref()?.category_channels;
        channels.get(family).map(String::as_str)
    }
}

/// The same rights as `GET /logs/settings`.
pub async fn settings_of(engine: &AEngine, visit: &Visit) -> Option<PublicationSettings> {
    let (db, guild_id) = (&engine.db, visit.guild_id());
    Sections::to_see(db, &visit.member, MODULE).await.ok()?;
    publication_settings::saved(db, guild_id)
        .await
        .inspect_err(|cause| tracing::warn!(%cause, guild_id, "réglages des journaux illisibles"))
        .ok()
}
