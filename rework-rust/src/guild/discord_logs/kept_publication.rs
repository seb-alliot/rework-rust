//! What the journals of a server follow, asked at every event: read whole, and believed for
//! ten seconds.
use runique::{prelude::*, translation::Lang};

use crate::{
    LOGS,
    formulaires::is_usually_published,
    publication_settings::{ChosenByServer, Places, PublicationSettings},
};
use base_database::server_part::ServerPart;
use base_memory::short_memory::ShortMemory;
use entities_servers::guild_log_event_config as event_setting;
use entities_settings::dashboard_feature_config as module_setting;
use guild_core::language::spoken;

const FRESH_FOR: Duration = Duration::from_secs(10);

static KNOWN: LazyLock<ShortMemory<Publication>> =
    LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

pub struct Publication {
    pub settings: PublicationSettings,
    pub(crate) places: Places,
    pub(crate) is_module_on: bool,
    /// The language the server chose for the bot.
    language: Option<String>,
    /// Whether each event is published, and the channel chosen for it alone. Those the
    /// server never set aren't there.
    events: HashMap<String, (bool, Option<String>)>,
}

impl Publication {
    pub async fn lately(db: &ADb, guild_id: &str) -> Result<Arc<Self>, DbErr> {
        KNOWN.recent(guild_id, Self::read(db, guild_id)).await
    }

    async fn read(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let module = search!(module_setting::Entity => GuildId eq guild_id, FeatureKey eq LOGS)
            .into_select()
            .select_only()
            .column(module_setting::Column::Enabled)
            .into_tuple::<bool>()
            .one(db);
        let events = search!(event_setting::Entity => GuildId eq guild_id)
            .into_select()
            .select_only()
            .columns([
                event_setting::Column::EventType,
                event_setting::Column::Enabled,
                event_setting::Column::ChannelId,
            ])
            .into_tuple::<(String, bool, Option<String>)>()
            .all(db);
        let chosen = ChosenByServer::of_server(db, guild_id);
        let (chosen, module, events) = tokio::try_join!(chosen, module, events)?;
        let (settings, places, language) = chosen.map(ChosenByServer::read).unwrap_or_default();
        let events = events.into_iter();
        Ok(Self {
            settings,
            places,
            is_module_on: module.unwrap_or(true),
            language,
            events: events
                .map(|(kind, is_published, channel)| (kind, (is_published, channel)))
                .collect(),
        })
    }

    pub(crate) fn publishes(&self, kind: &str) -> bool {
        let set = self.events.get(kind);
        set.map_or_else(
            || is_usually_published(kind),
            |(is_published, _)| *is_published,
        )
    }

    pub(crate) fn own_channel(&self, kind: &str) -> Option<&String> {
        let (_, channel) = self.events.get(kind)?;
        channel.as_ref().filter(|id| !id.is_empty())
    }
}

/// The language the bot speaks on the server. A failed read counts as no choice.
pub async fn spoken_lately(db: &ADb, guild_id: &str) -> Lang {
    let known = Publication::lately(db, guild_id).await.ok();
    let chosen = known.as_ref().and_then(|known| known.language.as_deref());
    spoken(guild_id, chosen).await
}
