//! The requests of a channel. One at a time for each member, and a silence after a refusal:
//! the owner would be told thirty times in ten seconds.
use runique::prelude::{
    HashMap,
    serde_json::{Value, json},
};

use super::RequestSettings;
use crate::renaming::moment;

/// Moments, in milliseconds.
#[derive(Clone, Copy)]
struct Pending {
    asked_at: i64,
    ends_at: i64,
}

/// By member. What has ended counts for nothing, and is dropped at the next request.
#[derive(Clone, Default)]
pub struct AccessRequests {
    pending: HashMap<String, Pending>,
    /// Until when they can't ask again.
    silences: HashMap<String, i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Recorded,
    /// Still without an answer, for as many milliseconds.
    AlreadyWaiting(i64),
    /// Refused not long ago: they may ask again in as many milliseconds.
    Silenced(i64),
}

impl AccessRequests {
    /// As the database keeps them. The time went on without the bot: what has ended since
    /// isn't taken back.
    pub(crate) fn read(saved: Option<&Value>, now: i64) -> Self {
        let entries = |list: &str| {
            let list = saved.and_then(|saved| saved.get(list));
            list.and_then(Value::as_array).into_iter().flatten()
        };
        let member = |entry: &Value| {
            let id = entry.get("userId")?.as_str()?;
            (!id.is_empty()).then(|| id.to_string())
        };
        let at = |entry: &Value, name: &str| entry.get(name).and_then(moment);
        let pending = entries("demandes").filter_map(|entry| {
            let pending = Pending {
                asked_at: at(entry, "demandeeA")?,
                ends_at: at(entry, "expireA")?,
            };
            Some((member(entry)?, pending))
        });
        let silences =
            entries("silences").filter_map(|entry| Some((member(entry)?, at(entry, "libereA")?)));
        let mut requests = Self {
            pending: pending.collect(),
            silences: silences.collect(),
        };
        requests.drop_ended(now);
        requests
    }

    pub(crate) fn to_json(&self, now: i64) -> Value {
        let pending = self.pending.iter().filter(|(_, one)| one.ends_at > now);
        let pending = pending.map(
            |(id, one)| json!({ "userId": id, "demandeeA": one.asked_at, "expireA": one.ends_at }),
        );
        let silences = self.silences.iter().filter(|(_, until)| **until > now);
        let silences = silences.map(|(id, until)| json!({ "userId": id, "libereA": until }));
        json!({
            "demandes": pending.collect::<Vec<_>>(),
            "silences": silences.collect::<Vec<_>>(),
        })
    }

    fn drop_ended(&mut self, now: i64) {
        self.pending.retain(|_, one| one.ends_at > now);
        self.silences.retain(|_, until| *until > now);
    }

    pub fn ask(&mut self, member_id: &str, settings: &RequestSettings, now: i64) -> Asked {
        self.drop_ended(now);
        if let Some(until) = self.silences.get(member_id) {
            return Asked::Silenced(until - now);
        }
        if let Some(pending) = self.pending.get(member_id) {
            return Asked::AlreadyWaiting(pending.ends_at - now);
        }
        let pending = Pending {
            asked_at: now,
            ends_at: now + settings.wait_ms,
        };
        self.pending.insert(member_id.to_string(), pending);
        Asked::Recorded
    }

    /// Whether a request still waits for its answer.
    pub fn is_waiting(&self, member_id: &str, now: i64) -> bool {
        let pending = self.pending.get(member_id);
        pending.is_some_and(|pending| pending.ends_at > now)
    }

    /// Whether they were refused not long ago.
    pub fn is_silenced(&self, member_id: &str, now: i64) -> bool {
        let until = self.silences.get(member_id);
        until.is_some_and(|until| *until > now)
    }

    /// They may enter: a former refusal no longer counts.
    pub fn accept(&mut self, member_id: &str) {
        self.pending.remove(member_id);
        self.silences.remove(member_id);
    }

    /// Even without a request: the owner has decided, and isn't asked twice.
    pub fn refuse(&mut self, member_id: &str, settings: &RequestSettings, now: i64) {
        self.pending.remove(member_id);
        let until = now + settings.silence_ms;
        self.silences.insert(member_id.to_string(), until);
    }
}
