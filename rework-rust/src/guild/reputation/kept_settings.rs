//! The settings of a server as the bot reads them at every thanks. They stay in Redis
//! under the key and in the shape of the TypeScript bot, which reads them there too.
use runique::prelude::*;

use super::tier_roles::{self, Tiers};
use base_database::data_server::data_server;
use base_memory::short_memory::ShortMemory;
use base_redis::shared_with_bot::{keep, kept_as};
use entities_progression::reputation_config::Entity;

/// A save of the dashboard forgets them at once: this only covers what it missed.
const KEPT_SECONDS: u64 = 300;
const FRESH_FOR: Duration = Duration::from_secs(5);

static KNOWN: LazyLock<ShortMemory<KeptSettings>> =
    LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptSettings {
    pub daily_limit: i32,
    pub reaction_enabled: bool,
    /// Plain emojis, or identifiers of a server's own.
    pub reaction_emojis: Vec<String>,
    pub xp_per_rep: i32,
    pub coins_per_rep: i32,
    pub announce_channel_id: Option<String>,
    pub min_account_age_days: i32,
    pub min_member_days: i32,
    pub same_member_cooldown_days: i32,
    pub excluded_role_ids: Vec<String>,
    pub excluded_channel_ids: Vec<String>,
    /// From the lowest.
    tiers: Vec<KeptTier>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeptTier {
    threshold: i32,
    role_id: String,
}

impl Default for KeptSettings {
    /// Those of a server that saved none.
    fn default() -> Self {
        Self {
            daily_limit: 3,
            reaction_enabled: false,
            reaction_emojis: Vec::new(),
            xp_per_rep: 0,
            coins_per_rep: 0,
            announce_channel_id: None,
            min_account_age_days: 0,
            min_member_days: 0,
            same_member_cooldown_days: 1,
            excluded_role_ids: Vec::new(),
            excluded_channel_ids: Vec::new(),
            tiers: Vec::new(),
        }
    }
}

impl KeptSettings {
    pub async fn read(engine: &AEngine, guild_id: &str) -> Result<Self, DbErr> {
        let key = format!("guild:{guild_id}:reputation-config");
        if let Some(kept) = kept_as::<Self>(engine, &key).await {
            return Ok(kept);
        }
        let settings = Self::saved(&engine.db, guild_id).await?;
        keep(engine, &key, &settings, KEPT_SECONDS).await;
        Ok(settings)
    }

    /// [`Self::read`], for what every reaction asks.
    pub async fn lately(engine: &AEngine, guild_id: &str) -> Result<Arc<Self>, DbErr> {
        KNOWN.recent(guild_id, Self::read(engine, guild_id)).await
    }

    async fn saved(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let data_id = data_server(db, guild_id).await;
        let row = search!(Entity => GuildId eq data_id.as_str()).first(db);
        let (row, tiers) = tokio::try_join!(row, tier_roles::tiers_of(db, &data_id))?;
        // The tiers belong to the settings: without them there is none.
        let Some(row) = row else {
            return Ok(Self::default());
        };
        let tiers = tiers.into_iter();
        Ok(Self {
            daily_limit: row.daily_limit,
            reaction_enabled: row.reaction_enabled,
            reaction_emojis: row.reaction_emojis.unwrap_or_default(),
            xp_per_rep: row.xp_per_rep,
            coins_per_rep: row.coins_per_rep,
            announce_channel_id: row.announce_channel_id,
            min_account_age_days: row.min_account_age_days,
            min_member_days: row.min_member_days,
            same_member_cooldown_days: row.same_member_cooldown_days,
            excluded_role_ids: row.excluded_role_ids.unwrap_or_default(),
            excluded_channel_ids: row.excluded_channel_ids.unwrap_or_default(),
            tiers: tiers
                .map(|(threshold, role_id)| KeptTier { threshold, role_id })
                .collect(),
        })
    }

    pub(super) fn tiers(&self) -> Tiers {
        let tiers = self.tiers.iter();
        tiers
            .map(|tier| (tier.threshold, tier.role_id.clone()))
            .collect()
    }
}
