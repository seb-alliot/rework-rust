//! The sanction chosen for a filter, unless Discord already gave as much or the member was
//! just sanctioned.
// Bot: autoSanction.ts, `applyAutoSanction`.
use redis::{AsyncCommands, ExistenceCheck, RedisResult, SetExpiry, SetOptions};
use runique::prelude::{AEngine, Duration, LazyLock, tracing};

use crate::{discord_filters::marks, message_filters::short_memory::ShortMemory};
use base_discord::server_content::server::Member;
use base_redis::connection::shared_redis;
use base_web::response::Failure;
use guild_automod::formulaires::emoji_ban::SANCTIONS;
use guild_moderation::applied_sanctions::{
    Person, Source,
    by_filter::{Chosen, give},
    jail,
};

pub const DELETE: &str = "DELETE";
/// Messages refused in a row cost one sanction.
const BETWEEN_SANCTIONS: u64 = 60;

/// `action` when a filter may be set to it, the removal alone otherwise.
pub fn known(action: &str) -> &str {
    let is_known = SANCTIONS.contains(&action);
    if is_known { action } else { DELETE }
}

pub struct Given<'a> {
    /// A quarantine becomes a timeout on a server without one.
    pub action: &'a str,
    pub is_done: bool,
}

/// Never fails: the message is gone already, and what couldn't be done is told as such.
pub async fn apply<'a>(
    engine: &AEngine,
    guild_id: &str,
    member: &Member,
    chosen: (&'a str, Option<i32>),
    reason: &str,
) -> Given<'a> {
    apply_from(engine, guild_id, member, chosen, (Source::Manual, reason)).await
}

/// The same with what a quarantine is written under.
pub async fn apply_from<'a>(
    engine: &AEngine,
    guild_id: &str,
    member: &Member,
    (action, duration_min): (&'a str, Option<i32>),
    (source, reason): (Source, &str),
) -> Given<'a> {
    let told = |action, is_done| Given { action, is_done };
    if action == DELETE {
        return told(action, true);
    }
    let user_id = member.id();
    if !marks::goes_further(engine, guild_id, user_id, action).await
        || !is_first_lately(engine, guild_id, user_id).await
    {
        return told(action, false);
    }
    let db = &engine.db;
    let sanctioned = async {
        let action = match action {
            "JAIL" if !jail::is_set_up(db, guild_id).await? => "TIMEOUT",
            action => action,
        };
        let chosen = Chosen {
            action,
            duration_min,
            source,
        };
        let whom = (&Person::from(member), Some(member));
        let given = give(db, guild_id, whom, chosen, reason).await?;
        Ok::<_, Failure>(told(action, given.is_some()))
    };
    sanctioned.await.unwrap_or_else(|failure| {
        tracing::warn!(
            ?failure,
            guild_id,
            user_id,
            action,
            "sanction d'un filtre impossible"
        );
        told(action, false)
    })
}

/// Takes the member for a minute, for the filters of the two bots. Redis silent, only what
/// this one gave counts.
// The same key as autoSanction.ts.
async fn is_first_lately(engine: &AEngine, guild_id: &str, user_id: &str) -> bool {
    static LATELY: LazyLock<ShortMemory<()>> =
        LazyLock::new(|| ShortMemory::new(Duration::from_secs(BETWEEN_SANCTIONS)));

    let key = format!("automod:auto-sanction:{guild_id}:{user_id}");
    if LATELY.recall(&key).is_some() {
        return false;
    }
    LATELY.keep(&key, ());
    let Some(mut redis) = shared_redis(engine) else {
        return true;
    };
    let only_first = SetOptions::default()
        .conditional_set(ExistenceCheck::NX)
        .with_expiration(SetExpiry::EX(BETWEEN_SANCTIONS));
    let set: RedisResult<Option<String>> = redis.set_options(key, "1", only_first).await;
    match set {
        Ok(set) => set.is_some(),
        Err(error) => {
            tracing::error!(%error, guild_id, "limite des sanctions hors d'atteinte");
            true
        }
    }
}
