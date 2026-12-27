//! What this page answers, as sent in JSON.
use std::collections::BTreeMap;

use runique::prelude::Serialize;

/// What another difficulty changes, or would.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DifficultyAnswer<P, C> {
    pub success: bool,
    pub difficulty: &'static str,
    pub updated: usize,
    pub preview: Vec<P>,
    #[serde(flatten)]
    pub counts: C,
    pub dry_run: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonsterCounts {
    pub protected_drops: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceCounts {
    pub protected_items: usize,
    pub catalog_items: u64,
}

/// A monster before and after, its statistics by their name.
#[derive(Serialize)]
pub struct RewrittenMonster<'a> {
    pub name: &'a str,
    pub level: i32,
    pub before: BTreeMap<&'static str, i32>,
    pub after: BTreeMap<&'static str, i32>,
}

#[derive(Serialize)]
pub struct RewrittenPrice {
    pub name: String,
    pub emoji: String,
    pub before: i32,
    pub after: i32,
}
