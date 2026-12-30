//! What a server doesn't want kept any longer, erased each night.
use std::collections::BTreeMap;

use runique::{chrono::TimeDelta, prelude::*};

use crate::LOGS;
use base_database::db::now;
use discord_shared::{failures::Failed, owner};
use entities_measures::{audit_event, audit_logger_config, message_log};
use entities_servers::guild;

/// The messages, for all the servers that keep them as long at once.
pub async fn erase_messages(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let servers: Vec<(String, i32)> =
        search!(guild::Entity => MessageLoggingEnabled eq true, MessageLoggingRetentionDays gt 0)
            .into_select()
            .select_only()
            .columns([
                guild::Column::Id,
                guild::Column::MessageLoggingRetentionDays,
            ])
            .into_tuple()
            .all(db)
            .await?;
    let mut by_days: BTreeMap<i32, Vec<String>> = BTreeMap::new();
    for (guild_id, days) in servers {
        by_days.entry(days).or_default().push(guild_id);
    }
    for (days, guild_ids) in by_days {
        if !owner::has(LOGS) {
            break;
        }
        let servers = guild_ids.len();
        let erased = message_log::Entity::delete_many()
            .filter(message_log::Column::GuildId.is_in(guild_ids))
            .filter(message_log::Column::CreatedAt.lt(days_ago(days)))
            .exec(db)
            .await;
        match erased.map(|erased| erased.rows_affected) {
            Ok(0) => {}
            Ok(erased) => tracing::info!(erased, servers, days, "messages archivés purgés"),
            Err(error) => tracing::error!(%error, days, "messages archivés non purgés"),
        }
    }
    Ok(())
}

/// The changes of the servers, each with what they were before.
pub async fn erase_changes(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let servers: Vec<(String, i32)> =
        search!(audit_logger_config::Entity => Enabled eq true, RetentionDays gt 0)
            .into_select()
            .select_only()
            .columns([
                audit_logger_config::Column::GuildId,
                audit_logger_config::Column::RetentionDays,
            ])
            .into_tuple()
            .all(db)
            .await?;
    for (guild_id, days) in servers {
        if !owner::has(LOGS) {
            break;
        }
        let erased = audit_event::Entity::delete_many()
            .filter(audit_event::Column::GuildId.eq(guild_id.as_str()))
            .filter(audit_event::Column::CreatedAt.lt(days_ago(days)))
            .exec(db)
            .await;
        match erased.map(|erased| erased.rows_affected) {
            Ok(0) => {}
            Ok(erased) => tracing::info!(erased, guild_id, "anciens changements purgés"),
            Err(error) => tracing::error!(%error, guild_id, "anciens changements non purgés"),
        }
    }
    Ok(())
}

fn days_ago(days: i32) -> NaiveDateTime {
    now() - TimeDelta::days(i64::from(days))
}
