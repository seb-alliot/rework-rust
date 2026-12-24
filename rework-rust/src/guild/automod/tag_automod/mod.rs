//! `/api/dashboard/guilds/{guild_id}/tag-automod`: what the bot does about the
//! server tags members display. A server blocks or allows tags by rule, and
//! lets the bot answer waves of arrivals wearing the same one.
//!
//! The preview of a rule and the scan of the whole server stay with the bot:
//! they need the members Discord gives it.
pub mod events;
mod fleet;
pub mod overview;
pub mod rules;
pub mod servers;
pub mod settings;

use std::ops::RangeInclusive;

use crate::serde_json::Value;
use runique::utils::aliases::ADb;

use crate::{
    common::{format::is_discord_id, response::Failure},
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
        journal,
    },
    routes::bot_rust::after_write::{self, tell_bot},
};

/// The section whose rights open the page. No module gates it.
const RAID_PROTECTION: &str = "raid_protection";

const JOURNAL: &str = "Automod des tags";

/// What the bot can do to a member, from the mildest to the harshest.
const ACTIONS: [&str; 10] = [
    "ALERT", "DM", "TICKET", "ROLE", "WARN", "TIMEOUT", "JAIL", "KICK", "SOFTBAN", "BAN",
];
/// The action kept when the one sent isn't known.
const MILDEST_ACTION: &str = "ALERT";

/// How long a sanction lasts, in minutes: a year at most.
const SANCTION_MINUTES: RangeInclusive<i32> = 1..=365 * 24 * 60;

#[derive(Clone, Copy)]
enum Doing {
    Reading,
    Writing,
    Removing,
}

/// Refuses a member the section doesn't let do this. An administrator does
/// everything.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
    let rights = Sections::of_any_module(db, member)
        .await?
        .rights(RAID_PROTECTION);
    if member.access.can_manage_settings() {
        return Ok(());
    }
    match doing {
        Doing::Reading if rights.can_view => Ok(()),
        Doing::Reading => Err(sections::closed(RAID_PROTECTION)),
        Doing::Writing if rights.can_configure => Ok(()),
        Doing::Removing if rights.can_delete => Ok(()),
        Doing::Writing | Doing::Removing => Err(sections::admins_only()),
    }
}

/// Refuses who may not write the settings nor the rules.
pub async fn check_write(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, Doing::Writing).await
}

/// Refuses who may not remove a rule.
pub async fn check_removal(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, Doing::Removing).await
}

/// The bot keeps the settings and the rules in memory, and tells the pages
/// open.
fn tell_changed(guild_id: &str) {
    tell_bot(guild_id, after_write::TAG_AUTOMOD);
}

async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: JOURNAL,
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}

/// A whole number within `limits`, rounded as JavaScript rounds. Only a JSON
/// number is one: the bot reads no text here.
fn whole(value: &Value, limits: &RangeInclusive<i32>) -> Option<i32> {
    let rounded = (value.as_f64()? + 0.5).floor();
    Some(rounded.clamp(f64::from(*limits.start()), f64::from(*limits.end())) as i32)
}

/// The same for a setting that `null` empties: `Some(None)` then.
fn whole_or_none(value: &Value, limits: &RangeInclusive<i32>) -> Option<Option<i32>> {
    if value.is_null() {
        Some(None)
    } else {
        whole(value, limits).map(Some)
    }
}

/// The action a text names, the mildest for one the bot doesn't know.
fn action(value: &Value) -> Option<&'static str> {
    value.as_str()?;
    Some(one_of(value, &ACTIONS).unwrap_or(MILDEST_ACTION))
}

/// `value` when it is one of `choices`.
fn one_of(value: &Value, choices: &[&'static str]) -> Option<&'static str> {
    let sent = value.as_str()?;
    choices.iter().copied().find(|choice| *choice == sent)
}

fn discord_id(value: &Value) -> Option<&str> {
    value.as_str().filter(|id| is_discord_id(id))
}
