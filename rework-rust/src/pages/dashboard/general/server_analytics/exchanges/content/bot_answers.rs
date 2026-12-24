//! What the bot answers about what the members post.
use std::collections::HashMap;

use runique::prelude::*;

/// What the bot answers to `/analytics/content`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) item_basis: String,
    pub(super) totals: HashMap<String, f64>,
    pub(super) previous: HashMap<String, f64>,
    pub(super) emojis: Vec<Emoji>,
    pub(super) reactions: Vec<Emoji>,
    pub(super) emoji_servers: Vec<Server>,
    pub(super) reaction_servers: Vec<Server>,
    pub(super) stickers: Vec<Sticker>,
    pub(super) sticker_servers: Vec<Server>,
    pub(super) domains: Vec<Domain>,
    pub(super) gif_channels: Vec<GifChannel>,
    pub(super) backfill: Option<Backfill>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Emoji {
    pub(super) key: String,
    pub(super) origin: String,
    pub(super) count: f64,
    pub(super) name: Option<String>,
    pub(super) image_url: Option<String>,
    pub(super) source_name: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Sticker {
    pub(super) key: String,
    pub(super) origin: String,
    pub(super) count: f64,
    pub(super) name: Option<String>,
    pub(super) image_url: String,
    pub(super) source_name: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Server {
    pub(super) guild_id: Option<String>,
    pub(super) name: Option<String>,
    pub(super) count: f64,
    pub(super) items: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Domain {
    pub(super) domain: String,
    pub(super) family: String,
    pub(super) count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct GifChannel {
    pub(super) channel_id: String,
    pub(super) name: Option<String>,
    pub(super) count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Backfill {
    pub(super) status: String,
    pub(super) processed: f64,
    pub(super) total: f64,
}

/// What `/emoji-bans` answers: the bans in force.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct BanList {
    pub(super) rules: Vec<BanRule>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct BanRule {
    pub(super) id: String,
    pub(super) kind: String,
    pub(super) key: String,
}
