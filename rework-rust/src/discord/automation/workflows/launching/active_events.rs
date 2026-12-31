//! The events a server has an automation for. Asked at each message, each reaction and each
//! arrival: without this list, a server without any would cost a query each time.
//!
//! In a network, the list is the one of the main server, which has the automations: written
//! for each server, those of the others would stay as they were after a change.
// Bot: workflowService.ts, `activeTriggerEvents`.
use runique::prelude::*;

use base_memory::short_memory::ShortMemory;
use base_redis::shared_with_bot::{keep, kept_as};
use entities_automations::workflow::{Column, Entity};

/// What the dashboard writes empties it at once; this is for what doesn't.
const KEPT_SECONDS: u64 = 60;
/// How long they are believed without asking Redis again: each message asks several times.
const FRESH_FOR: Duration = Duration::from_secs(5);

static KNOWN: LazyLock<ShortMemory<HashSet<String>>> =
    LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

/// Those of `data_id`, up to five seconds late.
pub async fn of(engine: &AEngine, data_id: &str) -> Result<Arc<HashSet<String>>, DbErr> {
    KNOWN.recent(data_id, read(engine, data_id)).await
}

/// Where the TypeScript bot keeps its own, else in the database.
async fn read(engine: &AEngine, data_id: &str) -> Result<HashSet<String>, DbErr> {
    let key = format!("guild:{data_id}:workflow-trigger-events");
    if let Some(events) = kept_as(engine, &key).await {
        return Ok(events);
    }
    let events: Vec<String> = search!(Entity => GuildId eq data_id, Enabled eq true)
        .into_select()
        .select_only()
        .column(Column::TriggerEvent)
        .distinct()
        .into_tuple()
        .all(&engine.db)
        .await?;
    keep(engine, &key, &events, KEPT_SECONDS).await;
    Ok(events.into_iter().collect())
}
