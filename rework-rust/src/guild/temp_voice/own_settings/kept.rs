//! Where they are kept: on the profile of the member, which the servers of a network may
//! share.
use runique::prelude::*;

use super::OwnSettings;
use base_database::{
    data_server::data_server_of,
    db::{create_or_change, now},
};
use entities_servers::member_profile::{ActiveModel, Column, Entity};

/// `None` when the member saved none, or when they can't be read: a channel opens without.
pub async fn read(db: &ADb, guild_id: &str, user_id: &str) -> Option<OwnSettings> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    let profile = search!(Entity => GuildId eq data_id.as_str(), UserId eq user_id);
    match profile.first(db).await {
        Ok(profile) => OwnSettings::of(profile?.temp_voice_saved_settings.as_ref()?),
        Err(error) => {
            tracing::warn!(%error, guild_id, user_id, "réglages vocaux du membre illisibles");
            None
        }
    }
}

pub async fn save(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    settings: &OwnSettings,
) -> Result<(), DbErr> {
    let profile = ActiveModel {
        guild_id: Set(data_server_of(db, guild_id, Entity).await),
        user_id: Set(user_id.to_string()),
        temp_voice_saved_settings: Set(Some(settings.to_json())),
        ..Default::default()
    };
    create_or_change(db, profile, &[Column::GuildId, Column::UserId]).await?;
    Ok(())
}

/// Someone without a profile has nothing to forget: none is created.
pub async fn forget(db: &ADb, guild_id: &str, user_id: &str) -> Result<(), DbErr> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    Entity::update_many()
        .set(ActiveModel {
            temp_voice_saved_settings: Set(None),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    Ok(())
}
