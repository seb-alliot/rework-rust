//! The slow mode the bot put on a channel where the tone rose, taken back: by the staff, or
//! by the bot once its time is over.
// Bot: aegisActions.ts, `liftSlowmode`.
use runique::prelude::*;

use base_database::db::now;
use base_discord::server_content::{
    channel_changes::{self, ChannelSettings},
    channels,
};
use base_web::response::Failure;
use entities_protection::aegis_detection::{Column, Entity, Model};

/// Gives the channel back the wait it had; `false` when that was already done, or when the
/// detection has no slow mode.
pub async fn lift(
    db: &ADb,
    guild_id: &str,
    detection: &Model,
    reason: &str,
) -> Result<bool, Failure> {
    let Some(before) = detection.previous_slowmode else {
        return Ok(false);
    };
    if detection.kind != "CONFLICT" || detection.restored_at.is_some() {
        return Ok(false);
    }
    let claimed = Entity::update_many()
        .col_expr(Column::RestoredAt, Expr::value(now()))
        .filter(Column::Id.eq(detection.id.as_str()))
        .filter(Column::RestoredAt.is_null())
        .exec(db)
        .await?;
    if claimed.rows_affected == 0 {
        return Ok(false);
    }
    let channel_id = detection.channel_id.as_str();
    let lifted = async {
        if channels::is_of_server(channel_id, guild_id).await? {
            let settings = ChannelSettings {
                seconds_between_messages: Some(u32::try_from(before).unwrap_or(0)),
                ..Default::default()
            };
            channel_changes::edit(channel_id, &settings, reason).await?;
        }
        Ok::<_, Failure>(())
    };
    if let Err(error) = lifted.await {
        tracing::warn!(?error, channel_id, "mode lent AegisAI non levé");
    }
    Ok(true)
}
