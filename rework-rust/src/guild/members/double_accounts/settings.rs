//! The roles of the workflow and the automatic detection, in the line of the
//! section (`dashboard_feature_configs`). Its switch is the module's own.
use runique::{
    prelude::{
        serde_json::{Map, Value},
        *,
    },
    utils::aliases::ADb,
};
use sea_orm::ActiveValue::Unchanged;

use super::DOUBLE_ACCOUNTS;
use base::cache::shared_with_bot::forget_server_at_once;
use entities_settings::dashboard_feature_config::{ActiveModel, Column, Entity};
use guild_core::{access::InGuild, journal};

/// Writes `settings` in place of those of the section; `false` when the server has
/// no line for it. Whoever calls it has checked the rights of the member.
pub async fn change(
    engine: &AEngine,
    member: &InGuild,
    settings: Map<String, Value>,
) -> Result<bool, DbErr> {
    let db = &engine.db;
    if !save_settings(db, &member.guild_id, settings).await? {
        return Ok(false);
    }
    let entry = journal::Entry {
        module: "Configuration",
        action: "Mise à jour module",
        details: &format!("Configuration du module \"{DOUBLE_ACCOUNTS}\" mise à jour."),
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(true)
}

async fn save_settings(
    db: &ADb,
    guild_id: &str,
    settings: Map<String, Value>,
) -> Result<bool, DbErr> {
    let line = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::FeatureKey.eq(DOUBLE_ACCOUNTS))
        .one(db)
        .await?;
    let Some(line) = line else {
        return Ok(false);
    };
    let row = ActiveModel {
        id: Unchanged(line.id),
        metadata: Set(Some(Value::Object(settings))),
        ..Default::default()
    };
    row.update(db).await?;
    Ok(true)
}
