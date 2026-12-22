//! Telling the pages open on a server that something changed there: they read
//! it again. The WebSocket they listen to is the bot's, so the bot is asked to
//! tell them.
use runique::prelude::{Duration, serde_json::json, tokio, tracing};

use super::internal;

/// The planning of the staff changed: tasks, lists of tasks, absences.
pub const PLANNING: &str = "planning_updated";
/// An event changed: its settings, its questions or who registered.
pub const EVENTS: &str = "events_updated";
/// A lottery changed, or one of its winners.
pub const LOTTERIES: &str = "lottery_updated";
/// A leveling season was planned, changed, opened or closed.
pub const SEASONS: &str = "seasons_updated";
/// A member got a notification.
pub const NOTIFICATIONS: &str = "notifications_updated";

const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// Tells the pages open on the server, without waiting for it: what changed is
/// already saved.
pub fn tell_pages(guild_id: &str, reason: &'static str) {
    let told = json!({ "guildId": guild_id, "reason": reason });
    tokio::spawn(async move {
        if let Err(why) = internal::tell("live-updates", &told, LONGEST_WAIT).await {
            tracing::warn!(reason, why, "pages ouvertes non prévenues");
        }
    });
}
