//! The changes the bot itself makes on a member. Discord sends them back as any other, out of
//! the chain of automations they come from: « when this role is given, take it away » and « when
//! it is taken away, give it » would answer each other for ever.
//!
//! An action says what it is about to change; what listens then goes on from its depth. The
//! roles given without the staff by the quests and the birthdays, maybe by the other bot, are
//! told through Redis instead: `base_redis::role_echoes`.
// Bot: roleEcho.ts, nicknameEcho.ts.
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use runique::prelude::{Duration, HashMap, LazyLock};

const KEPT_FOR: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Change {
    Added,
    Removed,
}

/// Where a change that Discord tells of comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Origin {
    Someone,
    /// An automation, at this depth.
    Automation(u32),
    /// The bot by itself: nothing follows.
    Quiet,
}

struct Awaited {
    since: Instant,
    depth: Option<u32>,
}

/// By what changes: see [`role_key`] and [`nickname_key`].
static AWAITED: LazyLock<Mutex<HashMap<String, Awaited>>> = LazyLock::new(Mutex::default);

fn awaited() -> MutexGuard<'static, HashMap<String, Awaited>> {
    AWAITED.lock().unwrap_or_else(PoisonError::into_inner)
}

fn role_key(guild_id: &str, user_id: &str, role_id: &str, change: Change) -> String {
    format!("role:{guild_id}:{user_id}:{role_id}:{change:?}")
}

fn nickname_key(guild_id: &str, user_id: &str, nickname: Option<&str>) -> String {
    let nickname = nickname.unwrap_or_default().trim();
    format!("nickname:{guild_id}:{user_id}:{nickname}")
}

/// A change expected from Discord, for thirty seconds.
pub struct Expected(String);

impl Expected {
    fn now(key: String, depth: Option<u32>) -> Self {
        let mut awaited = awaited();
        awaited.retain(|_, change| change.since.elapsed() < KEPT_FOR);
        let since = Instant::now();
        awaited.insert(key.clone(), Awaited { since, depth });
        Self(key)
    }

    /// The action failed: Discord won't send anything back.
    pub fn forget(self) {
        awaited().remove(&self.0);
    }
}

/// `depth` is the one of the automation that acts; without one, the change starts nothing.
/// Only for a change that will happen: nothing comes back of a role the member already has.
pub fn expect_role(
    guild_id: &str,
    user_id: &str,
    role_id: &str,
    change: Change,
    depth: Option<u32>,
) -> Expected {
    Expected::now(role_key(guild_id, user_id, role_id, change), depth)
}

/// `None` for a nickname taken away. The change starts nothing. Only for a nickname that will
/// change, like the roles.
pub fn expect_nickname(guild_id: &str, user_id: &str, nickname: Option<&str>) -> Expected {
    Expected::now(nickname_key(guild_id, user_id, nickname), None)
}

/// Answers once for each change expected.
fn take(key: &str) -> Origin {
    let known = awaited().remove(key);
    match known.filter(|change| change.since.elapsed() < KEPT_FOR) {
        Some(Awaited {
            depth: Some(depth), ..
        }) => Origin::Automation(depth),
        Some(_) => Origin::Quiet,
        None => Origin::Someone,
    }
}

pub(super) fn role_origin(guild_id: &str, user_id: &str, role_id: &str, change: Change) -> Origin {
    take(&role_key(guild_id, user_id, role_id, change))
}

pub(super) fn is_own_nickname(guild_id: &str, user_id: &str, nickname: Option<&str>) -> bool {
    take(&nickname_key(guild_id, user_id, nickname)) != Origin::Someone
}
