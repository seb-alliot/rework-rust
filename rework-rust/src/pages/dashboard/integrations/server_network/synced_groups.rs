//! What a server attached to a network shares with the main one, group by group.
use runique::prelude::*;

use tools::writing::translated_texts::text;

/// The groups the bot knows, and their names.
const GROUPS: [(&str, &str); 6] = [
    ("moderation", "network_group_moderation"),
    (STAFF, "network_group_staff"),
    ("tickets", "network_group_tickets"),
    ("progression", "network_group_progression"),
    ("economy", "network_group_economy"),
    ("forms", "network_group_forms"),
];

/// A server that keeps it for itself has its own team.
pub const STAFF: &str = "staff";

#[derive(Serialize)]
pub struct SyncedGroup {
    name: &'static str,
    label: String,
    is_synced: bool,
}

/// `kept`: the groups the server keeps for itself.
pub fn synced_groups(kept: &[String]) -> Vec<SyncedGroup> {
    GROUPS
        .iter()
        .map(|(name, label)| SyncedGroup {
            name,
            label: text(label),
            is_synced: !kept.iter().any(|kept| kept == name),
        })
        .collect()
}

/// The group a form names.
pub fn group_named(name: &str) -> Option<&'static str> {
    let mut names = GROUPS.iter().map(|(name, _)| *name);
    names.find(|each| *each == name)
}
