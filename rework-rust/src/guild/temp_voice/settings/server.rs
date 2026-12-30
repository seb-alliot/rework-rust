//! Those kept on the server itself: its generators, and who its staff is.
use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::DerivePartialModel,
};

use base_redis::shared_with_bot::kept_as;
use entities_servers::guild;

#[derive(Clone, Deserialize, DerivePartialModel)]
#[serde(rename_all = "camelCase")]
#[sea_orm(entity = "guild::Entity")]
pub struct ServerSettings {
    pub temp_voice_enabled: bool,
    pub(crate) temp_voice_channel_id: Option<String>,
    pub(crate) temp_voice_category_id: Option<String>,
    pub(crate) temp_voice_name_template: String,
    pub(crate) temp_voice_required_role_id: Option<String>,
    pub(crate) temp_voice_defaults: Option<Value>,
    pub(crate) temp_voice_generators: Option<Value>,
    base_staff_role_id: Option<String>,
    moderator_role_id: Option<String>,
    test_staff_role_id: Option<String>,
}

impl ServerSettings {
    /// Reads them where the TypeScript bot keeps the whole row for a minute, else in the
    /// database; `None` for a server it doesn't know, or that can't be read.
    pub async fn read(engine: &AEngine, guild_id: &str) -> Option<Self> {
        let kept = kept_as::<Self>(engine, &format!("guild:{guild_id}:config")).await;
        if kept.is_some() {
            return kept;
        }
        let row = guild::Entity::find_by_id(guild_id).into_partial_model();
        row.one(&engine.db).await.unwrap_or_else(|error| {
            tracing::warn!(%error, guild_id, "réglages du serveur illisibles pour les vocaux temporaires");
            None
        })
    }

    /// The roles whose members are of the staff, besides the administrators.
    pub fn staff_role_ids(&self) -> impl Iterator<Item = &str> {
        let roles = [
            &self.base_staff_role_id,
            &self.moderator_role_id,
            &self.test_staff_role_id,
        ];
        let roles = roles.into_iter().filter_map(Option::as_deref);
        roles.filter(|id| !id.is_empty())
    }
}
