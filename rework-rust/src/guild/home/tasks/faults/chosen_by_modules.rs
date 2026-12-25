//! What the modules chose in their own settings.
use runique::{prelude::*, utils::aliases::ADb};

use entities_settings::dashboard_feature_config as feature;

/// The key of a module, its two channels, the role it asks for and the one it
/// tells.
pub(super) type Chosen = (
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

pub(super) async fn chosen_by_modules(db: &ADb, guild_id: &str) -> Result<Vec<Chosen>, DbErr> {
    use feature::{Column, Entity};
    Entity::find()
        .select_only()
        .columns([
            Column::FeatureKey,
            Column::ChannelId,
            Column::SecondaryChannelId,
            Column::RequiredRoleId,
            Column::NotificationRoleId,
        ])
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::Enabled.eq(true))
        .into_tuple()
        .all(db)
        .await
}
