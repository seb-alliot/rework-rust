//! What the bot does in a channel, turned on or off from the dashboard.
use runique::prelude::*;

use crate::threads::auto_threads;
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::database::db::{now, read_column},
};
use entities_servers::guild::{ActiveModel, Column, Entity};
use forms_channels_management::{
    ChannelFeature,
    one_channel::channel_feature::{AUTO_THREAD, OF_ONE_CHANNEL, UNLOGGED},
};

/// Turns the feature on or off in the channel, and gives its name. Turning on one
/// that a single channel has takes it from the other.
pub async fn switch_feature(
    engine: &AEngine,
    guild_id: &str,
    channel_id: &str,
    sent: &ChannelFeature,
) -> Result<&'static str, DbErr> {
    let (db, is_on) = (&engine.db, sent.is_on());
    let feature = sent.feature();
    // The server only keeps a copy of those: their rules say it.
    if feature == AUTO_THREAD.0 {
        auto_threads::turn_in_channel(engine, guild_id, channel_id, is_on).await?;
        return Ok(AUTO_THREAD.1);
    }
    let single = OF_ONE_CHANNEL.into_iter().find(|(key, ..)| *key == feature);
    let name = if let Some((_, name, column)) = single {
        let channel = is_on.then(|| channel_id.to_string());
        Entity::update_many()
            .col_expr(column, Expr::value(channel))
            .col_expr(Column::UpdatedAt, Expr::value(now()))
            .filter(Column::Id.eq(guild_id))
            .exec(db)
            .await?;
        name
    } else {
        let saved: Option<Option<Vec<String>>> =
            read_column::<Entity, _>(db, Column::LogIgnoredChannelIds, (Column::Id, guild_id))
                .await?;
        let mut channels = saved.flatten().unwrap_or_default();
        if !is_on {
            channels.retain(|id| id != channel_id);
        } else if !channels.iter().any(|id| id == channel_id) {
            channels.push(channel_id.to_string());
        }
        let changes = ActiveModel {
            log_ignored_channel_ids: Set(Some(channels)),
            ..Default::default()
        };
        guild_core::save(db, guild_id, changes).await?;
        UNLOGGED.1
    };
    forget_server_at_once(engine, guild_id).await;
    Ok(name)
}
