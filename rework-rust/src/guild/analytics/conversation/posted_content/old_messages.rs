//! How far the bot is in counting the messages from before it came.
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};

use entities_servers::guild;

/// Where the bot is in the messages of old.
#[derive(Serialize)]
pub struct ShownBackfill {
    pub status: String,
    pub processed: i64,
    pub total: i64,
}

pub(super) async fn backfill_of(db: &ADb, guild_id: &str) -> Result<Option<ShownBackfill>, DbErr> {
    let kept: Option<Option<Value>> = search!(guild::Entity => Id eq guild_id)
        .into_select()
        .select_only()
        .column(guild::Column::ContentStatsBackfillStatus)
        .into_tuple()
        .one(db)
        .await?;
    let Some(kept) = kept.flatten().filter(|kept| !kept.is_null()) else {
        return Ok(None);
    };
    let count = |name: &str| kept.get(name).and_then(Value::as_i64).unwrap_or(0);
    Ok(Some(ShownBackfill {
        status: kept
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        processed: count("processedMessages"),
        total: count("totalMessages"),
    }))
}
