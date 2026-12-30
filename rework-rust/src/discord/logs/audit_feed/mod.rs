//! What Discord writes in the audit log of a server, kept a few minutes (`auditFeed.ts`):
//! only it says who did something, and its entry often comes a little after.
mod deletions;

use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard, PoisonError},
};

use runique::{
    chrono::TimeDelta,
    prelude::*,
    tokio::{sync::oneshot, time::timeout},
};
use twilight_model::{
    gateway::event::Event,
    guild::audit_log::{AuditLogChange, AuditLogEntry, AuditLogEventType},
};

pub use self::deletions::{who_deleted, who_deleted_many};
use crate::journal::Who;
use base_database::db::now;
use base_discord::{
    rights::{bot_rights, permissions::VIEW_AUDIT_LOG},
    server_content::server,
};
use base_writing::format::created_at_of_id;
use discord_shared::module::Heard;

/// Discord adds the messages a moderator deletes to the same entry for five minutes.
const KEPT_FOR: TimeDelta = TimeDelta::minutes(5);
const MOST_KEPT: usize = 100;
/// Older, an entry can't tell of what just happened.
const TELLS_FOR: TimeDelta = TimeDelta::seconds(15);
const PATIENCE: Duration = Duration::from_millis(2_500);

pub struct Noted {
    id: u64,
    pub kind: AuditLogEventType,
    target: Option<u64>,
    channel: Option<u64>,
    count: Option<u64>,
    by: Option<u64>,
    reason: Option<String>,
    pub changes: Vec<AuditLogChange>,
    /// The role or the member a rule of a channel is about, and whether it is a role.
    pub overwrite: Option<(u64, bool)>,
    at: NaiveDateTime,
}

impl Noted {
    fn of(entry: &AuditLogEntry) -> Self {
        let id = entry.id.get();
        let options = entry.options.as_ref();
        let count = options.and_then(|options| options.count.as_deref());
        let overwrite = options.and_then(|options| {
            let is_role = options.kind.as_deref() == Some("0");
            Some((options.id?.get(), is_role))
        });
        Self {
            id,
            kind: entry.action_type,
            target: entry.target_id.map(|id| id.get()),
            channel: options.and_then(|options| Some(options.channel_id?.get())),
            count: count.and_then(|count| count.parse().ok()),
            by: entry.user_id.map(|id| id.get()),
            reason: entry.reason.clone(),
            changes: entry.changes.clone(),
            overwrite,
            at: created_at_of_id(&id.to_string()).unwrap_or_else(now),
        }
    }

    fn is_younger_than(&self, age: TimeDelta) -> bool {
        now() - self.at <= age
    }
}

/// Who waits for an entry that didn't come yet.
struct Waiter {
    is_it: Box<dyn Fn(&Noted) -> bool + Send>,
    found: oneshot::Sender<Arc<Noted>>,
}

#[derive(Default)]
struct Feed {
    entries: HashMap<u64, VecDeque<Arc<Noted>>>,
    waiters: HashMap<u64, Vec<Waiter>>,
}

static FEED: LazyLock<Mutex<Feed>> = LazyLock::new(Mutex::default);

fn feed() -> MutexGuard<'static, Feed> {
    FEED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn on_entry(heard: &Heard) {
    let Event::GuildAuditLogEntryCreate(entry) = &heard.event else {
        return;
    };
    let Some(guild) = entry.guild_id else {
        return;
    };
    let noted = Arc::new(Noted::of(entry));
    let mut feed = feed();
    let entries = feed.entries.entry(guild.get()).or_default();
    entries.retain(|entry| entry.is_younger_than(KEPT_FOR));
    entries.push_back(Arc::clone(&noted));
    if entries.len() > MOST_KEPT {
        entries.pop_front();
    }

    let Some(waiters) = feed.waiters.remove(&guild.get()) else {
        return;
    };
    let mut others = Vec::new();
    for waiter in waiters {
        if waiter.found.is_closed() {
            continue;
        }
        if (waiter.is_it)(&noted) {
            // It may have stopped waiting just now.
            let _ = waiter.found.send(Arc::clone(&noted));
        } else {
            others.push(waiter);
        }
    }
    if !others.is_empty() {
        feed.waiters.insert(guild.get(), others);
    }
}

/// The entries of this kind still kept, the last first.
fn recent(guild: u64, kind: AuditLogEventType) -> Vec<Arc<Noted>> {
    let feed = feed();
    let entries = feed.entries.get(&guild).into_iter().flatten().rev();
    let entries = entries.filter(|entry| entry.kind == kind && entry.is_younger_than(KEPT_FOR));
    entries.cloned().collect()
}

/// The entry that tells of what just happened, waited for when it isn't there yet. `None`
/// at once when the bot can't read the audit log.
async fn find_or_wait(
    guild: u64,
    kind: AuditLogEventType,
    is_it: impl Fn(&Noted) -> bool + Send + 'static,
    longest: Duration,
) -> Option<Arc<Noted>> {
    find_any_or_wait(
        guild,
        move |entry| entry.kind == kind && is_it(entry),
        longest,
    )
    .await
}

/// The entry of one of these kinds about `target`, as [`find_or_wait`] finds it.
pub async fn entry_about(
    guild: u64,
    kinds: &'static [AuditLogEventType],
    target: u64,
) -> Option<Arc<Noted>> {
    let is_it = move |entry: &Noted| entry.target == Some(target) && kinds.contains(&entry.kind);
    find_any_or_wait(guild, is_it, PATIENCE).await
}

/// Who made the change of `target`, with their reason.
pub async fn who_did(guild: u64, kinds: &'static [AuditLogEventType], target: u64) -> Option<Who> {
    let entry = entry_about(guild, kinds, target).await?;
    Some(author_of(guild, entry.by?, entry.reason.clone()).await)
}

async fn find_any_or_wait(
    guild: u64,
    is_it: impl Fn(&Noted) -> bool + Send + 'static,
    longest: Duration,
) -> Option<Arc<Noted>> {
    let is_it = move |entry: &Noted| entry.is_younger_than(TELLS_FOR) && is_it(entry);
    let coming = {
        let mut feed = feed();
        let mut entries = feed.entries.get(&guild).into_iter().flatten().rev();
        if let Some(found) = entries.find(|entry| is_it(entry)) {
            return Some(Arc::clone(found));
        }
        let (found, coming) = oneshot::channel();
        let waiters = feed.waiters.entry(guild).or_default();
        waiters.retain(|waiter| !waiter.found.is_closed());
        waiters.push(Waiter {
            is_it: Box::new(is_it),
            found,
        });
        coming
    };
    if !may_come(guild).await {
        return None;
    }
    timeout(longest, coming).await.ok()?.ok()
}

/// Discord only sends the entries to who may read them. Unsure, they are waited for.
async fn may_come(guild: u64) -> bool {
    let guild_id = guild.to_string();
    let Some(rights) = bot_rights::on_server(&guild_id).await else {
        return true;
    };
    let Ok(server) = server::server(&guild_id).await else {
        return true;
    };
    let server = (*server).as_ref();
    server.and_then(|server| rights.grants(server, VIEW_AUDIT_LOG)) != Some(false)
}

/// Who an entry names, with their reason.
pub async fn author_of(guild: u64, user: u64, reason: Option<String>) -> Who {
    let id = user.to_string();
    let member = server::member(&guild.to_string(), &id).await.ok();
    let member = member.as_deref().and_then(Option::as_ref);
    let tag = member.map(|member| member.user.tag());
    Who {
        tag: tag.unwrap_or_else(|| format!("Utilisateur {id}")),
        id,
        reason,
    }
}
