//! What each member just did, in memory: it only serves for seconds. A restart forgets all of
//! it, which is better than a sanction on half of what happened.
// Bot: spam/activityStore.ts.
use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard, PoisonError},
};

use runique::prelude::{Arc, HashMap, HashSet, LazyLock, Utc};

use guild_raid_protection::spam::judgement::{Before, Written};

/// The messages kept of each member.
const MOST_MESSAGES: usize = 25;
/// In milliseconds, as all the times here. Without typing for that long, what is typed next
/// is another message.
const SAME_TYPING_WITHIN: i64 = 3 * 60 * 1000;
const FORGOTTEN_AFTER: i64 = 15 * 60 * 1000;
/// A raid doesn't fill the memory: past it, the first members met are forgotten.
const MOST_MEMBERS: usize = 20_000;
/// The silent members are looked for once every so many events.
const SWEPT_EVERY: u32 = 500;

/// The server, then the member.
type Key = (String, String);

#[derive(Default)]
struct Member {
    messages: VecDeque<Arc<Written>>,
    last_typing_at: Option<i64>,
    typing_since: Option<i64>,
    changed_at: i64,
}

#[derive(Default)]
struct Activity {
    members: HashMap<Arc<Key>, Member>,
    /// The same members, the first met first.
    in_order: VecDeque<Arc<Key>>,
    /// The servers where somebody was seen typing.
    typing_told: HashSet<String>,
    since_sweep: u32,
}

static ACTIVITY: LazyLock<Mutex<Activity>> = LazyLock::new(Mutex::default);

fn activity() -> MutexGuard<'static, Activity> {
    ACTIVITY.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Activity {
    fn member(&mut self, guild_id: &str, user_id: &str) -> &mut Member {
        let key = Arc::new((guild_id.to_string(), user_id.to_string()));
        if !self.members.contains_key(&key) {
            self.in_order.push_back(Arc::clone(&key));
        }
        self.members.entry(key).or_default()
    }

    fn make_room(&mut self, now: i64) {
        self.since_sweep += 1;
        if self.since_sweep >= SWEPT_EVERY {
            self.since_sweep = 0;
            let Self {
                members, in_order, ..
            } = self;
            members.retain(|_, member| now - member.changed_at <= FORGOTTEN_AFTER);
            in_order.retain(|key| members.contains_key(key));
        }
        while self.members.len() > MOST_MEMBERS
            && let Some(first) = self.in_order.pop_front()
        {
            self.members.remove(&first);
        }
    }
}

/// Notes a message, and gives what its author did before it.
pub fn note_message(guild_id: &str, user_id: &str, message: Arc<Written>) -> Before {
    let now = message.at;
    let mut activity = activity();
    let is_typing_told = activity.typing_told.contains(guild_id);
    let member = activity.member(guild_id, user_id);
    member
        .messages
        .retain(|sent| now - sent.at <= FORGOTTEN_AFTER);
    let before = Before {
        messages: member.messages.iter().cloned().collect(),
        last_typing_at: member.last_typing_at,
        // Sent: what is typed next is another message.
        typing_since: member.typing_since.take(),
        is_typing_told,
    };
    member.messages.push_back(message);
    if member.messages.len() > MOST_MESSAGES {
        member.messages.pop_front();
    }
    member.changed_at = now;
    activity.make_room(now);
    before
}

pub fn note_typing(guild_id: &str, user_id: &str) {
    let now = Utc::now().timestamp_millis();
    let mut activity = activity();
    if !activity.typing_told.contains(guild_id) {
        activity.typing_told.insert(guild_id.to_string());
    }
    let member = activity.member(guild_id, user_id);
    let last = member.last_typing_at.replace(now);
    let goes_on = last.is_some_and(|last| now - last <= SAME_TYPING_WITHIN);
    if !goes_on || member.typing_since.is_none() {
        member.typing_since = Some(now);
    }
    member.changed_at = now;
    // Many type and never send anything, on the servers without the anti-spam above all.
    activity.make_room(now);
}
