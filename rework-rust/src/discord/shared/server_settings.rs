//! What a command needs to know of its server before it runs.
use runique::prelude::*;
use runique::sea_orm::DerivePartialModel;

use base_redis::shared_with_bot::kept_as;
use entities_servers::guild;

#[derive(Clone, Deserialize, DerivePartialModel)]
#[serde(rename_all = "camelCase")]
#[sea_orm(entity = "guild::Entity")]
pub struct ServerSettings {
    pub language: Option<String>,
    /// The other bot that serves it: one of its own, or a white label.
    pub instance_id: Option<String>,
    /// Whether what its members do may be counted.
    pub analytics_enabled: bool,
    /// Whether the words of their messages may be too.
    #[serde(default)]
    pub word_stats_enabled: bool,
    /// Who and where the modules of progression give nothing and answer nothing.
    #[serde(default)]
    pub progression_blacklist_user_ids: Option<Vec<String>>,
    #[serde(default)]
    pub progression_blacklist_role_ids: Option<Vec<String>>,
    #[serde(default)]
    pub progression_blacklist_channel_ids: Option<Vec<String>>,
}

impl ServerSettings {
    /// Reads them where the TypeScript bot keeps the whole row for a minute, else in the
    /// database; `None` for a server it doesn't know.
    pub async fn read(engine: &AEngine, guild_id: &str) -> Result<Option<Self>, DbErr> {
        let kept = kept_as::<Self>(engine, &format!("guild:{guild_id}:config")).await;
        if kept.is_some() {
            return Ok(kept);
        }
        guild::Entity::find_by_id(guild_id)
            .into_partial_model()
            .one(&engine.db)
            .await
    }
}
