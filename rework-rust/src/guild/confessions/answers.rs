//! What this page answers, as sent in JSON. Never who wrote a confession: an
//! administrator reads it on Discord, where each reading is kept.
use runique::prelude::Serialize;

use super::settings::Settings;
use entities_community_life::confession::ConfessionStatus;

#[derive(Serialize)]
pub struct ConfessionsAnswer<'a> {
    pub config: Settings,
    pub confessions: Vec<ListedConfession<'a>>,
    pub reveals: Vec<ListedReveal<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedConfession<'a> {
    pub number: i32,
    pub content: &'a str,
    pub created_at: String,
    pub deleted_at: Option<String>,
    pub status: &'a ConfessionStatus,
    /// Those still there.
    pub replies: i64,
}

/// An administrator who read the name of an author.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedReveal<'a> {
    pub id: String,
    pub revealed_by: &'a str,
    pub reason: Option<&'a str>,
    pub created_at: String,
    /// Of the confession, for one of its replies too.
    pub number: i32,
    pub is_reply: bool,
    pub revealed_by_name: &'a str,
}

#[derive(Serialize)]
pub struct SavedSettings {
    pub config: Settings,
}
