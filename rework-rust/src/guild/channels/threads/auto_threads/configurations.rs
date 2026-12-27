//! The configurations of a server, read and shown.
use runique::prelude::Serialize;
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
    utils::aliases::ADb,
};
use sea_orm::TransactionTrait;

use base_cache::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_channels::auto_thread_config::{Column, Entity, Model};
use entities_servers::guild;
use guild_core::{hold_server, save};

/// Past this, nobody can tell in which order they are tried.
pub(super) const MOST_IN_CHANNEL: usize = 10;

/// To call after any write. The server keeps the list of the channels where a
/// configuration is on, which the view by channel reads: it is rebuilt, and the
/// bot reads the configurations again.
pub(super) async fn changed(engine: &AEngine, guild_id: &str) {
    if let Err(error) = mirror_channels(&engine.db, guild_id).await {
        tracing::warn!(%error, guild_id, "salons en auto-thread non recopiés sur le serveur");
    }
    forget_server_at_once(engine, guild_id).await;
}

/// The server is held first: of two changes at once, the last to copy sees both.
async fn mirror_channels(db: &ADb, guild_id: &str) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    hold_server(&transaction, guild_id).await?;
    let channels: Vec<String> = Entity::find()
        .select_only()
        .column(Column::ChannelId)
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::Enabled.eq(true))
        .distinct()
        .order_by_asc(Column::ChannelId)
        .into_tuple()
        .all(&transaction)
        .await?;
    let changes = guild::ActiveModel {
        auto_thread_channels: Set(Some(channels)),
        ..Default::default()
    };
    save(&transaction, guild_id, changes).await?;
    transaction.commit().await
}

/// Each server of a network keeps its own configurations.
pub(super) fn of_channel(guild_id: &str, channel_id: &str) -> Select<Entity> {
    Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::ChannelId.eq(channel_id))
}

/// The configuration `id` of the server; refused when it has none.
pub(super) async fn find_configuration<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    id: &str,
) -> Result<Model, Failure> {
    let found = search!(Entity => Id eq id, GuildId eq guild_id)
        .into_select()
        .one(db)
        .await?;
    found.ok_or_else(not_found)
}

pub(super) fn not_found() -> Failure {
    let why = t("api.auto_thread_config_not_found");
    Failure::refused(StatusCode::NOT_FOUND, &why)
}

pub(super) async fn all_configurations(
    db: &ADb,
    guild_id: &str,
) -> Result<Vec<ShownConfig>, DbErr> {
    let configs = search!(
        Entity => GuildId eq guild_id, asc ChannelId, asc Position, asc CreatedAt
    )
    .all(db)
    .await?;
    Ok(configs.into_iter().map(ShownConfig::from).collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownConfig {
    pub id: String,
    pub guild_id: String,
    pub channel_id: String,
    pub name: String,
    pub enabled: bool,
    pub position: i32,
    pub trigger: String,
    pub conditions: Option<Value>,
    pub naming_mode: String,
    pub naming_rules: Option<Value>,
    pub archive_minutes: i32,
    pub rename_permission: String,
    pub allow_bots: bool,
    pub thread_count: i32,
    pub reject_action: String,
    pub reject_delay_seconds: i32,
    pub reject_message: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl From<Model> for ShownConfig {
    fn from(config: Model) -> Self {
        Self {
            id: config.id,
            guild_id: config.guild_id,
            channel_id: config.channel_id,
            name: config.name,
            enabled: config.enabled,
            position: config.position,
            trigger: config.trigger,
            conditions: config.conditions,
            naming_mode: config.naming_mode,
            naming_rules: config.naming_rules,
            archive_minutes: config.archive_minutes,
            rename_permission: config.rename_permission,
            allow_bots: config.allow_bots,
            thread_count: config.thread_count,
            reject_action: config.reject_action,
            reject_delay_seconds: config.reject_delay_seconds,
            reject_message: config.reject_message,
            created_at: iso_date(&config.created_at),
            updated_at: iso_date(&config.updated_at),
        }
    }
}
