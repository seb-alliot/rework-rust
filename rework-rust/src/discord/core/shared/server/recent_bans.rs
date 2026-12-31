//! The bans lifted for good. A soft ban is a ban lifted at once, which Discord doesn't tell
//! apart: one that lasted less than a minute isn't a sanction lifted.
use std::{sync::Mutex, time::Instant};

use runique::prelude::{Duration, HashMap};
use twilight_model::gateway::{event::Event, payload::incoming::BanRemove};

use base_locks::LockAnyway;

const SOFT_BAN: Duration = Duration::from_secs(60);

/// By server and member. Each listener has its own: it takes away what it looked for.
#[derive(Default)]
pub struct RecentBans(Mutex<HashMap<(u64, u64), Instant>>);

impl RecentBans {
    /// Told of the bans and of their ends, gives those that end a sanction.
    pub fn lifted<'a>(&self, event: &'a Event) -> Option<&'a BanRemove> {
        let mut recent = self.0.lock_anyway();
        match event {
            Event::BanAdd(ban) => {
                recent.retain(|_, banned_at| banned_at.elapsed() <= SOFT_BAN);
                recent.insert((ban.guild_id.get(), ban.user.id.get()), Instant::now());
                None
            }
            Event::BanRemove(ban) => {
                let banned_at = recent.remove(&(ban.guild_id.get(), ban.user.id.get()));
                let is_soft = banned_at.is_some_and(|banned_at| banned_at.elapsed() <= SOFT_BAN);
                (!is_soft).then_some(ban)
            }
            _ => None,
        }
    }
}
