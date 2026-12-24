//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

#[derive(Serialize)]
pub struct PlayedFloor {
    pub index: usize,
    pub floor: i32,
    pub variant: String,
    pub chance: i32,
    pub name: String,
    pub arrivals: i64,
    pub cleared: i64,
    pub deaths: i64,
    pub left: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownInsights {
    pub finished_runs: i64,
    pub average_floor: f64,
    pub death_rate: i64,
    pub top_killers: Vec<ListedKiller>,
    pub deadliest_floor: Value,
    pub cards: Vec<PlayedFloor>,
}

#[derive(Serialize)]
pub struct ListedKiller {
    pub name: String,
    pub deaths: i64,
}
