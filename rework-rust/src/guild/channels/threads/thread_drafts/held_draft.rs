//! A draft held while it changes, so that two requests don't cross.
use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use super::{Draft, KEPT_SECONDS, Making, connection, draft_not_found, find, read, unavailable};
use base_web::response::Failure;
use guild_core::access::InGuild;
use redis::{AsyncCommands, RedisResult, aio::ConnectionManager};

/// Two changes go one after the other: each writes a whole draft, a page sends its
/// fields while a row is being saved, and two new ones can't take the same place.
pub(super) static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A draft nothing else changes until it is saved. Dropped, it stays as it was.
pub struct HeldDraft {
    pub(super) redis: ConnectionManager,
    pub(super) key: String,
    /// The names of the fields it takes.
    pub(super) names: &'static [&'static str],
    pub draft: Draft,
    pub(super) _turn: tokio::sync::MutexGuard<'static, ()>,
}

/// Holds the draft `id`, refused as `opened` does.
pub async fn hold_draft(
    engine: &AEngine,
    member: &InGuild,
    making: Making,
    id: &str,
) -> Result<HeldDraft, Failure> {
    find(engine, member, making, id)
        .await?
        .ok_or_else(draft_not_found)
}

/// Holds the new button `id` of the saved panel `panel_id`.
pub async fn hold_new_button(
    engine: &AEngine,
    member: &InGuild,
    panel_id: &str,
    id: &str,
) -> Result<HeldDraft, Failure> {
    let held = hold_draft(engine, member, Making::Button, id).await?;
    if held.draft.panel_id.as_deref() == Some(panel_id) {
        Ok(held)
    } else {
        Err(draft_not_found())
    }
}

/// Drops the draft `id`. One that is already gone is no failure.
pub async fn forget(
    engine: &AEngine,
    member: &InGuild,
    making: Making,
    id: &str,
) -> Result<(), Failure> {
    match find(engine, member, making, id).await? {
        Some(held) => held.forget().await,
        None => Ok(()),
    }
}

/// Drops the drafts `ids` together. One that is already gone is no failure.
pub async fn forget_all(
    engine: &AEngine,
    member: &InGuild,
    making: Making,
    ids: &[&str],
) -> Result<(), Failure> {
    if ids.is_empty() {
        return Ok(());
    }
    let mut redis = connection(engine)?;
    let _turn = TURN.lock().await;
    let keys = making.keys(member);
    let places = read(&mut redis, &keys).await?;
    let is_dropped = |draft: Draft| ids.contains(&draft.id.as_str());
    let dropped: Vec<&String> = keys
        .iter()
        .zip(places)
        .filter_map(|(key, draft)| draft.is_some_and(is_dropped).then_some(key))
        .collect();
    if dropped.is_empty() {
        return Ok(());
    }
    let _: usize = redis.del(dropped).await.map_err(unavailable)?;
    Ok(())
}

impl HeldDraft {
    /// Takes the fields of `sent` it knows.
    pub fn take(&mut self, mut sent: Map<String, Value>) {
        for name in self.names {
            if let Some(value) = sent.remove(*name) {
                self.draft.settings.insert((*name).to_string(), value);
            }
        }
    }

    /// Keeps it for an hour more.
    pub async fn save(mut self) -> Result<Draft, Failure> {
        let text = serde_json::to_string(&self.draft)?;
        let kept: RedisResult<()> = self
            .redis
            .set_ex(self.key.as_str(), text, KEPT_SECONDS)
            .await;
        kept.map_err(unavailable)?;
        Ok(self.draft)
    }

    /// Leaves its place to another one.
    pub async fn forget(mut self) -> Result<(), Failure> {
        let _: usize = self
            .redis
            .del(self.key.as_str())
            .await
            .map_err(unavailable)?;
        Ok(())
    }
}
