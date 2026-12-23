//! The words written the most over thirty days.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{Reading, key_days_ago};
use crate::entities::{
    guild,
    guild_word_stat::{Column, Entity},
};

const READ_DAYS: i64 = 30;
const SHOWN: u64 = 60;

pub async fn read(reading: &Reading<'_>) -> Result<Value, DbErr> {
    let settings = guild::Entity::find_by_id(reading.guild_id)
        .select_only()
        .columns([
            guild::Column::WordStatsEnabled,
            guild::Column::MessageLoggingEnabled,
            guild::Column::WordStatsBackfillStatus,
        ])
        .into_tuple::<(bool, bool, Option<Value>)>()
        .one(reading.db);
    let words = Entity::find()
        .select_only()
        .column(Column::Word)
        .column_as(Column::Count.sum(), "uses")
        .filter(Column::GuildId.eq(reading.guild_id))
        .filter(Column::DateKey.gte(key_days_ago(READ_DAYS)))
        .group_by(Column::Word)
        .order_by_desc(Column::Count.sum())
        .order_by_asc(Column::Word)
        .limit(SHOWN)
        .into_tuple::<(String, Option<i64>)>()
        .all(reading.db);
    let (settings, words) = tokio::try_join!(settings, words)?;
    let (enabled, recording, backfill) = settings.unwrap_or_default();
    let words: Vec<Value> = words
        .into_iter()
        .map(|(word, uses)| json!({ "word": word, "count": uses.unwrap_or(0) }))
        .collect();
    Ok(json!({
        "enabled": enabled,
        "messageLoggingEnabled": recording,
        // How far the messages already recorded were counted.
        "backfill": backfill
            .filter(|status| !status.is_null())
            .unwrap_or_else(|| json!({ "status": "NOT_STARTED" })),
        "topWords": words,
    }))
}
