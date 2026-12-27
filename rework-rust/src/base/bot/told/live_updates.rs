//! Telling the pages open on a server that something changed there: they read
//! it again. The WebSocket they listen to is the bot's, so the bot is asked to
//! tell them.
use runique::prelude::{Duration, Serialize, tokio, tracing};

/// The planning of the staff changed: tasks, lists of tasks, absences.
pub const PLANNING: &str = "planning_updated";
/// An event changed: its settings, its questions or who registered.
pub const EVENTS: &str = "events_updated";
/// A lottery changed, or one of its winners.
pub const LOTTERIES: &str = "lottery_updated";
/// The settings of the drops changed.
pub const DROPS: &str = "drops_updated";
/// A leveling season was planned, changed, opened or closed.
pub const SEASONS: &str = "seasons_updated";
/// The settings of the reputation changed.
pub const REPUTATION: &str = "reputation_updated";
/// The clans changed: their settings, one of them, or what a member owes.
pub const CLANS: &str = "clans_updated";
/// A tournament of the module was created, changed or removed.
pub const TOURNAMENTS: &str = "tournament_updated";
/// A ticket changed: its lock, its name, its state.
pub const TICKETS: &str = "tickets_updated";
/// A member got a notification.
pub const NOTIFICATIONS: &str = "notifications_updated";

const LONGEST_WAIT: Duration = Duration::from_secs(5);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Update {
    guild_id: String,
    reason: &'static str,
}

/// Tells the pages open on the server, without waiting for it: what changed is
/// already saved.
pub fn tell_pages(guild_id: &str, reason: &'static str) {
    let told = Update {
        guild_id: guild_id.to_string(),
        reason,
    };
    tokio::spawn(async move {
        if let Err(why) = super::send_to_bot_and_wait("live-updates", &told, LONGEST_WAIT).await {
            tracing::warn!(reason, why, "pages ouvertes non prévenues");
        }
    });
}
