//! Who moved or disconnected members, by the audit log (`voiceAuditAttribution.ts`). Its
//! entries name no target: Discord adds what a moderator does to the same one, whose count
//! grows. So a name is only given when a single moderator acted, as many times as there
//! were members moved. Nothing proves either that a member acted alone.
use std::sync::{Mutex, PoisonError};

use runique::{chrono::TimeDelta, prelude::*, tokio::sync::Mutex as Turn};
use twilight_model::guild::audit_log::AuditLogEventType::{MemberDisconnect, MemberMove};

use crate::LOGS;
use base_bot::told::voice_intents::VoiceAct;
use base_database::db::now;
use base_discord::{DiscordError, requests::api::as_bot, server_content::server::bot_id};
use base_writing::format::created_at_of_id;
use discord_shared::owner;

/// Older and never seen, nothing tells what an entry counted since.
const RECENT: TimeDelta = TimeDelta::seconds(12);

/// What each entry counted when it was last read.
#[derive(Default)]
struct Reading {
    counts: HashMap<String, u64>,
    /// Which time the bot had the module: see [`owner::times_taken`].
    taken: u32,
}

/// By server and act; one batch at a time.
type Readings = HashMap<(u64, u16), Arc<Turn<Reading>>>;

static READINGS: LazyLock<Mutex<Readings>> = LazyLock::new(Mutex::default);

fn reading(guild: u64, act: VoiceAct) -> Arc<Turn<Reading>> {
    let mut readings = READINGS.lock().unwrap_or_else(PoisonError::into_inner);
    let key = (guild, number(act));
    readings.entry(key).or_default().clone()
}

/// As the audit log names it.
pub fn number(act: VoiceAct) -> u16 {
    u16::from(match act {
        VoiceAct::Move => MemberMove,
        VoiceAct::Disconnect => MemberDisconnect,
    })
}

pub async fn forget(guild: u64, act: VoiceAct) {
    reading(guild, act).lock().await.counts.clear();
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
    options: Option<Options>,
}

#[derive(Deserialize)]
struct Options {
    #[serde(default)]
    count: Option<String>,
    #[serde(default)]
    channel_id: Option<String>,
}

impl Entry {
    fn count(&self) -> u64 {
        let count = self.options.as_ref().and_then(|told| told.count.as_deref());
        count.and_then(|count| count.parse().ok()).unwrap_or(1)
    }

    fn is_towards(&self, channel: u64) -> bool {
        let options = self.options.as_ref();
        let towards = options.and_then(|told| told.channel_id.as_deref());
        towards.and_then(|id| id.parse().ok()) == Some(channel)
    }

    /// What it counted before the acts being judged.
    fn known_count(&self, known: &HashMap<String, u64>) -> u64 {
        if let Some(count) = known.get(&self.id) {
            return *count;
        }
        let made_at = created_at_of_id(&self.id).unwrap_or_default();
        if now() - made_at <= RECENT {
            0
        } else {
            self.count()
        }
    }
}

async fn read(guild: u64, act: VoiceAct) -> Result<(Vec<Entry>, String), DiscordError> {
    let kind = number(act);
    let path = format!("/guilds/{guild}/audit-logs?action_type={kind}&limit=10");
    let (log, own_id) = tokio::try_join!(as_bot::<AuditLog>(&path), bot_id())?;
    Ok((log.audit_log_entries, own_id))
}

/// Who did each act, in the order of `channels`: where a member was moved to, `None` for
/// one who was disconnected.
pub async fn judge(guild: u64, act: VoiceAct, channels: &[Option<u64>]) -> Vec<Option<u64>> {
    let reading = reading(guild, act);
    let mut reading = reading.lock().await;
    let taken = owner::times_taken(LOGS);
    if reading.taken != taken {
        *reading = Reading {
            taken,
            ..Reading::default()
        };
    }
    let (entries, own_id) = match read(guild, act).await {
        Ok(read) => read,
        Err(error) => {
            tracing::debug!(%error, guild, "journal d'audit vocal illisible");
            // What these acts added will never be told apart.
            reading.counts.clear();
            return vec![None; channels.len()];
        }
    };
    let known = &reading.counts;
    let before: HashMap<String, u64> = entries
        .iter()
        .map(|entry| (entry.id.clone(), entry.known_count(known)))
        .collect();
    let mut after = before.clone();

    let mut authors: HashMap<Option<u64>, Option<u64>> = HashMap::new();
    for channel in channels {
        if authors.contains_key(channel) {
            continue;
        }
        let acts = channels.iter().filter(|other| *other == channel).count();
        let mut added = 0;
        let mut moderators: HashSet<Option<&str>> = HashSet::new();
        for entry in &entries {
            if channel.is_some_and(|channel| !entry.is_towards(channel)) {
                continue;
            }
            let count = entry.count();
            let more = count.saturating_sub(before.get(&entry.id).copied().unwrap_or(count));
            // Settled in any case: the rest would be taken for the next act.
            after.insert(entry.id.clone(), count);
            // What this bot does is announced, and isn't judged here.
            if more == 0 || entry.user_id.as_deref() == Some(own_id.as_str()) {
                continue;
            }
            added += more;
            moderators.insert(entry.user_id.as_deref());
        }
        let is_enough = usize::try_from(added).is_ok_and(|added| added >= acts);
        let alone = moderators.iter().next().copied().flatten();
        let alone = alone.filter(|_| moderators.len() == 1 && is_enough);
        authors.insert(*channel, alone.and_then(|id| id.parse().ok()));
    }
    reading.counts = after;
    let author_of = |channel: &Option<u64>| authors.get(channel).copied().flatten();
    channels.iter().map(author_of).collect()
}
