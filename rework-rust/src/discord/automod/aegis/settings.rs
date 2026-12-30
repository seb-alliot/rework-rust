//! What the server set AegisAI to, asked at every message.
// Bot: aegisConfig.ts.
use std::ops::Deref;

use runique::prelude::*;

use super::api::Models;
use crate::message_filters::short_memory::ShortMemory;
use discord_shared::server_settings::ServerSettings;
use entities_protection::aegis_config::{Entity, Model};
use guild_core::{free_plan, network::data_server};

/// A change made on the dashboard is followed after this long, a consent taken back too.
const FRESH_FOR: Duration = Duration::from_secs(5);

static KNOWN: LazyLock<ShortMemory<Option<Arc<Settings>>>> =
    LazyLock::new(|| ShortMemory::new(FRESH_FOR));
static COUNTED: LazyLock<ShortMemory<bool>> = LazyLock::new(|| ShortMemory::new(FRESH_FOR));

pub struct Settings {
    chosen: Model,
    /// On the free plan, the staff decides of everything: the bot never acts alone.
    pub is_review_only: bool,
}

impl Deref for Settings {
    type Target = Model;

    fn deref(&self) -> &Model {
        &self.chosen
    }
}

impl Settings {
    fn of(mut chosen: Model, is_free: bool) -> Self {
        if is_free {
            chosen.conflict_enabled = false;
            chosen.harassment_enabled = false;
            chosen.distress_enabled = false;
            chosen.analyze_threads = false;
            chosen.analyze_voice_chats = false;
            chosen.analyze_nicknames = false;
            chosen.analyze_tickets = false;
            chosen.ticket_priority_boost = false;
        }
        Self {
            chosen,
            is_review_only: is_free,
        }
    }

    /// Whether AegisAI may learn from the messages. Never asked, it is no.
    pub fn shares_messages(&self) -> bool {
        self.training_consent == Some(true)
    }

    pub fn models(&self) -> Models {
        Models {
            toxicity: self.analyze_toxicity,
            emotion: self.analyze_emotions,
        }
    }
}

/// Those of a server whose messages leave for AegisAI: it is on, or off but the server
/// shares its messages.
pub async fn to_send(db: &ADb, guild_id: &str) -> Result<Option<Arc<Settings>>, DbErr> {
    let known = match KNOWN.recall(guild_id) {
        Some(known) => known,
        None => KNOWN.keep(guild_id, read(db, guild_id).await?),
    };
    let settings = (*known).clone();
    Ok(settings.filter(|settings| settings.enabled || settings.shares_messages()))
}

/// Those of a server where AegisAI is on.
pub async fn when_on(db: &ADb, guild_id: &str) -> Result<Option<Arc<Settings>>, DbErr> {
    let settings = to_send(db, guild_id).await?;
    Ok(settings.filter(|settings| settings.enabled))
}

async fn read(db: &ADb, guild_id: &str) -> Result<Option<Arc<Settings>>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let Some(chosen) = search!(Entity => GuildId eq data_id).first(db).await? else {
        return Ok(None);
    };
    let is_free = free_plan::is_on(db, guild_id).await?;
    Ok(Some(Arc::new(Settings::of(chosen, is_free))))
}

/// Whether the server lets what its members do be counted. What can't be read isn't.
pub async fn is_counted(engine: &AEngine, guild_id: &str) -> bool {
    if let Some(is_counted) = COUNTED.recall(guild_id) {
        return *is_counted;
    }
    match ServerSettings::read(engine, guild_id).await {
        Ok(found) => {
            let is_counted = found.is_some_and(|settings| settings.analytics_enabled);
            *COUNTED.keep(guild_id, is_counted)
        }
        Err(error) => {
            tracing::warn!(%error, guild_id, "accord du serveur illisible, rien n'est compté");
            false
        }
    }
}
