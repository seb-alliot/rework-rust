//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownVision<'a> {
    pub lists: Vec<Value>,
    pub reviews: Vec<ShownReview<'a>>,
    pub guild_catalog_count: u64,
    pub global_catalog_count: u64,
    pub blocked_total: i64,
    pub max_lists: u8,
}

#[derive(Serialize)]
pub struct BlocksAnswer<'a> {
    pub blocks: Vec<ShownBlock<'a>>,
}

#[derive(Serialize)]
pub struct ImagesAnswer<'a> {
    pub images: Vec<ShownImage<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownImage<'a> {
    pub id: &'a str,
    pub filename: Option<&'a str>,
    pub thumb: Option<&'a str>,
    pub source: &'a str,
    pub status: &'a str,
    pub hits: i32,
    pub last_seen_at: Option<String>,
    pub parent_id: Option<&'a str>,
    pub created_at: String,
    pub added_by: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownReview<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub list_id: Option<&'a str>,
    pub match_id: Option<&'a str>,
    pub score: f64,
    pub author_id: &'a str,
    pub channel_id: &'a str,
    pub message_id: Option<&'a str>,
    pub sha256: &'a str,
    pub fingerprint: &'a str,
    pub thumb: Option<&'a str>,
    pub status: &'a str,
    pub review_message_id: Option<&'a str>,
    pub handled_by: Option<&'a str>,
    pub handled_at: Option<String>,
    pub created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownBlock<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub author_id: &'a str,
    pub channel_id: &'a str,
    pub list_id: Option<&'a str>,
    pub match_id: Option<&'a str>,
    pub kind: &'a str,
    pub similarity: Option<f64>,
    pub sanction: &'a str,
    pub reason: &'a str,
    pub created_at: String,
}
