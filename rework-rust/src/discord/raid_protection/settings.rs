//! The protection of a server, as the dashboard and `/protection` write it. Its own, even
//! inside a network.
use runique::prelude::*;

use base_database::db::create_or_change;
use base_discord::{
    requests::messages::{Message, post},
    server_content::channels,
};
use base_redis::shared_with_bot::forget_server_at_once;
use discord_automod::message_filters::short_memory::ShortMemory;
use entities_protection::raid_protection_config::{ActiveModel, Column, Entity, Model};

/// `None` for a server that never set anything.
pub async fn read(db: &ADb, guild_id: &str) -> Result<Option<Model>, DbErr> {
    search!(Entity => GuildId eq guild_id).first(db).await
}

/// The same, asked at every message: a change is followed within a few seconds.
pub async fn recent(db: &ADb, guild_id: &str) -> Result<Arc<Option<Model>>, DbErr> {
    static RECENT: LazyLock<ShortMemory<Option<Model>>> =
        LazyLock::new(|| ShortMemory::new(Duration::from_secs(5)));

    if let Some(settings) = RECENT.recall(guild_id) {
        return Ok(settings);
    }
    let settings = read(db, guild_id).await?;
    Ok(RECENT.keep(guild_id, settings))
}

/// Writes what `changes` sets, the rest staying as it is.
pub async fn save(engine: &AEngine, guild_id: &str, changes: ActiveModel) -> Result<Model, DbErr> {
    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        ..changes
    };
    let saved = create_or_change(&engine.db, row, &[Column::GuildId]).await?;
    forget_server_at_once(engine, guild_id).await;
    Ok(saved)
}

/// Tells the staff of an invitation, in the channel chosen for it, else in the one of the
/// raids. A channel out of reach is only logged.
pub async fn tell_of_invitation(settings: &Model, message: &Message) {
    let chosen = settings.invite_alert_channel_id.as_deref();
    let chosen = chosen.or(settings.anti_raid_alert_channel_id.as_deref());
    let Some(channel_id) = chosen.filter(|id| !id.is_empty()) else {
        return;
    };
    let posted = async {
        if let Some(channel) = channels::to_write_in(&settings.guild_id, channel_id).await? {
            post(&channel.id, message).await?;
        }
        Ok::<_, base_discord::DiscordError>(())
    };
    if let Err(error) = posted.await {
        tracing::warn!(%error, channel_id, "alerte d'invitation non postée");
    }
}
