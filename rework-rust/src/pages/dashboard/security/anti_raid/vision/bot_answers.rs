//! What the bot answers about the images.
use runique::prelude::*;

/// `/raid-protection/vision`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub(super) lists: Vec<List>,
    pub(super) reviews: Vec<Review>,
    pub(super) guild_catalog_count: i64,
    pub(super) global_catalog_count: i64,
    pub(super) blocked_total: i64,
    pub(super) max_lists: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct List {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) enabled: bool,
    pub(super) review_channel_id: Option<String>,
    pub(super) sanction: Option<String>,
    pub(super) duration_min: Option<i64>,
    pub(super) image_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Review {
    pub(super) id: String,
    pub(super) list_id: Option<String>,
    pub(super) score: f64,
    pub(super) author_id: String,
    pub(super) channel_id: String,
    pub(super) thumb: Option<String>,
    pub(super) created_at: DateTime<Utc>,
}

/// `/raid-protection/vision/blocks`.
#[derive(Deserialize)]
pub struct Blocks {
    pub(super) blocks: Vec<Block>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Block {
    pub(super) author_id: String,
    pub(super) channel_id: String,
    pub(super) kind: String,
    pub(super) similarity: Option<f64>,
    pub(super) sanction: String,
    pub(super) created_at: DateTime<Utc>,
}

/// `/raid-protection/vision/images?list=`.
#[derive(Deserialize)]
pub struct Images {
    pub(super) images: Vec<Image>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Image {
    pub(super) id: String,
    pub(super) filename: Option<String>,
    pub(super) thumb: Option<String>,
    pub(super) source: String,
    pub(super) status: String,
    pub(super) hits: i64,
    pub(super) parent_id: Option<String>,
}
