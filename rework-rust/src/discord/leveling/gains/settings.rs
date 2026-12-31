//! What a server chose of the XP its members gain.
use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::DerivePartialModel,
};

use base_memory::short_memory::ShortMemory;
use base_redis::shared_with_bot::kept_as;
use entities_progression::level_config;

const FRESH_FOR: Duration = Duration::from_secs(5);

static KNOWN: LazyLock<ShortMemory<Option<GainSettings>>> =
    LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

#[derive(Deserialize, DerivePartialModel)]
#[serde(rename_all = "camelCase")]
#[sea_orm(entity = "level_config::Entity")]
pub struct GainSettings {
    pub enabled: bool,
    pub xp_min: i32,
    pub xp_max: i32,
    pub cooldown_seconds: i32,
    pub vocal_xp_per_min: i32,
    ignored_channels: Option<Vec<String>>,
    ignored_roles: Option<Vec<String>>,
    /// What some roles multiply the gains by.
    xp_multipliers: Option<Value>,
    length_bonus_enabled: bool,
    length_bonus_threshold: i32,
    length_bonus_max_multiplier: f64,
    pub voice_require_unmuted: bool,
    pub voice_require_undeafened: bool,
    pub voice_ignore_afk_channel: bool,
    pub voice_min_members: i32,
}

impl GainSettings {
    /// Where the TypeScript bot keeps the whole row for a minute, else in the database;
    /// `None` for a server that never opened its levels, and for one that closed them.
    pub async fn read(engine: &AEngine, guild_id: &str) -> Result<Option<Self>, DbErr> {
        let kept = kept_as::<Self>(engine, &format!("guild:{guild_id}:level_config")).await;
        let settings = match kept {
            Some(kept) => Some(kept),
            None => {
                level_config::Entity::find_by_id(guild_id)
                    .into_partial_model()
                    .one(&engine.db)
                    .await?
            }
        };
        Ok(settings.filter(|settings: &Self| settings.enabled))
    }

    /// [`Self::read`], for what every message asks.
    pub async fn lately(engine: &AEngine, guild_id: &str) -> Result<Arc<Option<Self>>, DbErr> {
        KNOWN.recent(guild_id, Self::read(engine, guild_id)).await
    }

    pub fn ignores_channel(&self, channel_id: &str) -> bool {
        listed(&self.ignored_channels).any(|id| id == channel_id)
    }

    pub fn ignores_one_of(&self, role_ids: &[String]) -> bool {
        listed(&self.ignored_roles).any(|id| role_ids.iter().any(|role_id| role_id == id))
    }

    /// The best of what the roles multiply a gain by, never under 1.
    pub fn multiplier_of(&self, role_ids: &[String]) -> f64 {
        let Some(Value::Object(by_role)) = &self.xp_multipliers else {
            return 1.0;
        };
        let given = role_ids.iter().filter_map(|id| by_role.get(id)?.as_f64());
        given.fold(1.0, f64::max)
    }

    /// What a message of `length` characters multiplies its gain by: more and more, up to
    /// the length the server chose.
    pub fn length_factor(&self, length: usize) -> f64 {
        let (threshold, most) = (
            self.length_bonus_threshold,
            self.length_bonus_max_multiplier,
        );
        if !self.length_bonus_enabled || threshold <= 0 || most <= 1.0 {
            return 1.0;
        }
        let reached = f64::min(1.0, length as f64 / f64::from(threshold));
        1.0 + reached * (most - 1.0)
    }
}

fn listed(ids: &Option<Vec<String>>) -> impl Iterator<Item = &str> {
    ids.iter().flatten().map(String::as_str)
}
