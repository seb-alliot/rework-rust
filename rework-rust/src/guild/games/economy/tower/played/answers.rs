//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;

#[derive(Serialize)]
pub struct PlayedFloor<'a> {
    pub index: usize,
    pub floor: i32,
    pub variant: &'a str,
    pub chance: i32,
    pub name: &'a str,
    pub arrivals: i64,
    pub cleared: i64,
    pub deaths: i64,
    pub left: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownInsights<'a> {
    pub finished_runs: i64,
    pub average_floor: f64,
    pub death_rate: i64,
    pub top_killers: Vec<ListedKiller>,
    pub deadliest_floor: Option<DeadliestFloor<'a>>,
    pub cards: Vec<PlayedFloor<'a>>,
}

#[derive(Serialize)]
pub struct ListedKiller {
    pub name: String,
    pub deaths: i64,
}

/// The floor that killed the most, a variant counting for itself.
#[derive(Serialize)]
pub struct DeadliestFloor<'a> {
    pub floor: i32,
    pub variant: &'a str,
    pub label: String,
    pub name: &'a str,
    pub deaths: i64,
}
