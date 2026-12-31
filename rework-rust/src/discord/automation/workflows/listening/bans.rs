//! The bans lifted. A soft ban is a ban lifted at once, which Discord doesn't tell apart: one
//! that lasted less than a minute isn't a sanction lifted.
use std::{sync::Mutex, time::Instant};

use runique::prelude::{Duration, HashMap, LazyLock, serde_json::json};
use twilight_model::gateway::event::Event;

use super::{now_ms, start};
use base_locks::LockAnyway;
use discord_shared::{checks::failures::Failed, module::Heard, sending::calls::tag_of};

const SOFT_BAN: Duration = Duration::from_secs(60);

/// By server and member.
static RECENT: LazyLock<Mutex<HashMap<(u64, u64), Instant>>> = LazyLock::new(Mutex::default);

fn note(guild: u64, member: u64) {
    let mut recent = RECENT.lock_anyway();
    recent.retain(|_, banned_at| banned_at.elapsed() <= SOFT_BAN);
    recent.insert((guild, member), Instant::now());
}

fn was_just_banned(guild: u64, member: u64) -> bool {
    let mut recent = RECENT.lock_anyway();
    let banned_at = recent.remove(&(guild, member));
    banned_at.is_some_and(|banned_at| banned_at.elapsed() <= SOFT_BAN)
}

pub async fn on_change(heard: &Heard) -> Result<(), Failed> {
    match &heard.event {
        Event::BanAdd(ban) => note(ban.guild_id.get(), ban.user.id.get()),
        Event::BanRemove(ban) => {
            if was_just_banned(ban.guild_id.get(), ban.user.id.get()) {
                return Ok(());
            }
            let guild_id = ban.guild_id.to_string();
            start(heard, &guild_id, "sanction:revoked", || {
                json!({
                    "guildId": guild_id,
                    "targetId": ban.user.id.to_string(),
                    "targetTag": tag_of(&ban.user),
                    "moderatorId": "",
                    "type": "UNBAN",
                    "sanctionId": null,
                    "timestamp": now_ms(),
                })
            })
            .await;
        }
        _ => {}
    }
    Ok(())
}
