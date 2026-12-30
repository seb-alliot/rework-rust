//! Who deleted a message: Discord doesn't say it with the deletion.
use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use runique::prelude::*;
use twilight_model::guild::audit_log::AuditLogEventType::{MessageBulkDelete, MessageDelete};

use super::{Noted, author_of, find_or_wait, recent};
use crate::{journal::Who, messages::memory::Remembered};
use base_discord::requests::api::as_bot;

const PATIENCE_FOR_ONE: Duration = Duration::from_millis(1_500);
const PATIENCE_FOR_MANY: Duration = Duration::from_millis(2_500);
const MOST_TOLD: usize = 1_000;

/// How many deletions of each entry a journal already told of, the oldest entry first.
static TOLD: Mutex<BTreeMap<u64, u64>> = Mutex::new(BTreeMap::new());

fn told() -> MutexGuard<'static, BTreeMap<u64, u64>> {
    TOLD.lock().unwrap_or_else(PoisonError::into_inner)
}

fn mark_told(entry: u64, count: u64) {
    let mut told = told();
    told.insert(entry, count);
    if told.len() > MOST_TOLD {
        told.pop_first();
    }
}

/// Without an entry about it, nobody but its author touched the message.
pub async fn who_deleted(guild: u64, message: &Remembered) -> Who {
    let author = Who {
        id: message.author.to_string(),
        tag: message.author_tag.clone(),
        reason: None,
    };
    let (target, channel) = (message.author, message.channel);
    let is_about = move |entry: &Noted| {
        entry.target == Some(target) && entry.channel.is_none_or(|told| told == channel)
    };

    let is_new = move |entry: &Noted| is_about(entry) && !told().contains_key(&entry.id);
    if let Some(entry) = find_or_wait(guild, MessageDelete, is_new, PATIENCE_FOR_ONE).await {
        mark_told(entry.id, entry.count.unwrap_or(1));
        return match entry.by {
            Some(user) => author_of(guild, user, entry.reason.clone()).await,
            None => author,
        };
    }

    // The next ones of the same moderator are only added to the entry, in silence.
    let mut candidates = recent(guild, MessageDelete);
    candidates.retain(|entry| is_about(entry));
    if candidates.is_empty() {
        return author;
    }
    let Some(entries) = read_again(guild).await else {
        return author;
    };
    for candidate in candidates {
        let id = candidate.id.to_string();
        let Some(entry) = entries.iter().find(|entry| entry.id == id) else {
            continue;
        };
        let count = entry.count();
        let known = told().get(&candidate.id).copied();
        if count > known.unwrap_or(candidate.count.unwrap_or(1)) {
            mark_told(candidate.id, count);
            let user = entry.user_id.as_deref().and_then(|id| id.parse().ok());
            return match user {
                Some(user) => author_of(guild, user, entry.reason.clone()).await,
                None => author,
            };
        }
    }
    author
}

/// The entry names the channel and how many messages went.
pub async fn who_deleted_many(guild: u64, channel: u64, count: usize) -> Option<Who> {
    let is_it = move |entry: &Noted| {
        let is_as_many = |told: u64| usize::try_from(told) == Ok(count);
        entry.target == Some(channel) && entry.count.is_none_or(is_as_many)
    };
    let entry = find_or_wait(guild, MessageBulkDelete, is_it, PATIENCE_FOR_MANY).await?;
    Some(author_of(guild, entry.by?, entry.reason.clone()).await)
}

#[derive(Deserialize)]
struct AuditLog {
    audit_log_entries: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    id: String,
    user_id: Option<String>,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    options: Option<Options>,
}

#[derive(Deserialize)]
struct Options {
    #[serde(default)]
    count: Option<String>,
}

impl Entry {
    fn count(&self) -> u64 {
        let count = self.options.as_ref().and_then(|told| told.count.as_deref());
        count.and_then(|count| count.parse().ok()).unwrap_or(1)
    }
}

async fn read_again(guild: u64) -> Option<Vec<Entry>> {
    let kind = u16::from(MessageDelete);
    let path = format!("/guilds/{guild}/audit-logs?action_type={kind}&limit=10");
    match as_bot::<AuditLog>(&path).await {
        Ok(log) => Some(log.audit_log_entries),
        Err(error) => {
            tracing::warn!(%error, guild, "journal d'audit illisible");
            None
        }
    }
}
