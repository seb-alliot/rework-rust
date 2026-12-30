//! Whether a member may open one more thread with a button (`checkThreadPanelOpen`).
use runique::prelude::*;

use super::{
    applied::{AppliedPanel, PanelButton},
    on_discord,
    opened::{self, Earlier},
};
use base_database::db::now;

/// Who uses the button.
pub struct Opener<'a> {
    pub guild_id: &'a str,
    pub member_id: &'a str,
    pub role_ids: &'a [String],
    /// Who manages the server is only stopped by a panel that is off.
    pub manages_server: bool,
}

pub enum OpenRefusal {
    Off,
    Roles,
    /// So many seconds are left to wait.
    Cooldown(i64),
    /// The member has as many threads as the button allows.
    Limit(usize),
}

/// Why the member can't open a thread with `button` now; `None` when they can.
pub async fn refusal(
    db: &ADb,
    panel: &AppliedPanel,
    button: &PanelButton,
    opener: &Opener<'_>,
) -> Result<Option<OpenRefusal>, DbErr> {
    if !panel.is_on {
        return Ok(Some(OpenRefusal::Off));
    }
    if opener.manages_server {
        return Ok(None);
    }
    let allowed = &button.allowed_role_ids;
    // `@everyone` has the server's identifier, and Discord doesn't list it.
    let has_role = |id: &String| id == opener.guild_id || opener.role_ids.contains(id);
    if !allowed.is_empty() && !allowed.iter().any(has_role) {
        return Ok(Some(OpenRefusal::Roles));
    }
    if button.cooldown_seconds <= 0 && button.max_open_per_member == 0 {
        return Ok(None);
    }
    let earlier = opened::earlier(db, &panel.id, &button.id, opener.member_id).await?;
    if let Some(last) = earlier.first() {
        let elapsed = now().signed_duration_since(last.created_at).num_seconds();
        let left = button.cooldown_seconds - elapsed;
        if button.cooldown_seconds > 0 && left > 0 {
            return Ok(Some(OpenRefusal::Cooldown(left)));
        }
    }
    let limit = button.max_open_per_member;
    if limit > 0 && count_open(db, opener.guild_id, &earlier).await >= limit {
        return Ok(Some(OpenRefusal::Limit(limit)));
    }
    Ok(None)
}

/// How many of these threads are still open. A message is enough to bring back an archived
/// one, and Discord archives them by itself: what the rows say is set right on the way.
async fn count_open(db: &ADb, guild_id: &str, threads: &[Earlier]) -> usize {
    if threads.is_empty() {
        return 0;
    }
    let going_on = match on_discord::going_on(guild_id).await {
        Ok(going_on) => going_on,
        // Better to refuse a thread too many than to go past the limit.
        Err(error) => {
            tracing::warn!(%error, guild_id, "fils ouverts illisibles");
            let open = threads.iter().filter(|thread| thread.closed_at.is_none());
            return open.count();
        }
    };
    let is_open = |thread: &Earlier| going_on.contains(&thread.thread_id);
    for is_closed in [true, false] {
        let wrong = threads.iter().filter(|thread| {
            is_open(thread) != is_closed && thread.closed_at.is_some() != is_closed
        });
        let wrong: Vec<&str> = wrong.map(|thread| thread.thread_id.as_str()).collect();
        if let Err(error) = opened::note_closed(db, &wrong, is_closed).await {
            tracing::warn!(%error, guild_id, "état des fils non corrigé");
        }
    }
    threads.iter().filter(|thread| is_open(thread)).count()
}
