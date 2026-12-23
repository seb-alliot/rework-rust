//! Kotbo Vision (`VisionPanel.svelte`): what it blocked, the images it doubts,
//! the lists of the server and their images. The list opened is `?list=` of the
//! address, `server` being the server's own catalog.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::settings::{VISION_SANCTIONS, durations};
use crate::pages::dashboard::security::settings_cards::{Pick, label_of};
use crate::pages::dashboard::shared::{
    form_choices::{Choice, channel_name},
    translated_texts::{ago, text, text_with},
};

/// How many images are sent at once.
pub const UPLOAD_BATCH: usize = 25;

/// `/raid-protection/vision`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    lists: Vec<List>,
    reviews: Vec<Review>,
    guild_catalog_count: i64,
    global_catalog_count: i64,
    blocked_total: i64,
    max_lists: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct List {
    id: String,
    name: String,
    enabled: bool,
    review_channel_id: Option<String>,
    sanction: Option<String>,
    duration_min: Option<i64>,
    image_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    id: String,
    list_id: Option<String>,
    score: f64,
    author_id: String,
    channel_id: String,
    thumb: Option<String>,
    created_at: DateTime<Utc>,
}

/// `/raid-protection/vision/blocks`.
#[derive(Deserialize)]
pub struct Blocks {
    blocks: Vec<Block>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Block {
    author_id: String,
    channel_id: String,
    kind: String,
    similarity: Option<f64>,
    sanction: String,
    created_at: DateTime<Utc>,
}

/// `/raid-protection/vision/images?list=`.
#[derive(Deserialize)]
pub struct Images {
    images: Vec<Image>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Image {
    id: String,
    filename: Option<String>,
    thumb: Option<String>,
    source: String,
    status: String,
    hits: i64,
    parent_id: Option<String>,
}

#[derive(Serialize)]
pub struct Panel {
    stats: Vec<Stat>,
    blocks: Vec<BlockRow>,
    reviews: Vec<ReviewCard>,
    catalog: CatalogRow,
    lists: Vec<ListRow>,
    can_create: bool,
    create_placeholder: String,
    /// What to say once a list is made, read in the answer.
    created: String,
    /// The list opened, with its images; `None` before one is.
    opened: Option<Opened>,
}

#[derive(Serialize)]
struct Stat {
    label: String,
    value: String,
}

#[derive(Serialize)]
struct BlockRow {
    author: String,
    channel: String,
    sanction: String,
    found: String,
    when: String,
}

#[derive(Serialize)]
struct ReviewCard {
    id: String,
    thumb: String,
    score: String,
    list: String,
    author: String,
    place: String,
}

#[derive(Serialize)]
struct CatalogRow {
    href: String,
    count: String,
    is_open: bool,
}

#[derive(Serialize)]
struct ListRow {
    id: String,
    name: String,
    href: String,
    details: String,
    enabled: bool,
    is_open: bool,
    delete_confirm: String,
    channels: Vec<Pick>,
    sanctions: Vec<Pick>,
    durations: Vec<Pick>,
    shows_duration: bool,
}

#[derive(Serialize)]
struct Opened {
    /// `null` for the server's catalog, as the bot takes it.
    list_id: String,
    title: String,
    drop_hint: String,
    images: Vec<ImageCard>,
}

#[derive(Serialize)]
struct ImageCard {
    id: String,
    name: String,
    thumb: String,
    origin: String,
    is_allowed: bool,
    flip: String,
    flip_label: String,
}

impl Panel {
    /// `page`: the address of the tab, to which `?list=` is added.
    pub fn of(
        overview: Overview,
        blocks: Option<Blocks>,
        opened: Option<(String, Option<Images>)>,
        page: &str,
        channels: &[Choice],
    ) -> Self {
        let channel = |id: &str| channel_name(id, channels);
        let list_name = |id: &Option<String>| {
            id.as_ref().map(|id| {
                overview
                    .lists
                    .iter()
                    .find(|list| list.id == *id)
                    .map_or("?", |list| list.name.as_str())
                    .to_string()
            })
        };
        let opened_id = opened.as_ref().map(|(id, _)| id.clone());
        let percent = |value: f64| format!("{} %", (value * 100.0).round());
        Self {
            stats: vec![
                Stat {
                    label: text("vis_stat_blocked"),
                    value: overview.blocked_total.to_string(),
                },
                Stat {
                    label: text("vis_stat_global"),
                    value: overview.global_catalog_count.to_string(),
                },
                Stat {
                    label: text("vis_server_catalog"),
                    value: overview.guild_catalog_count.to_string(),
                },
                Stat {
                    label: text("vis_stat_lists"),
                    value: format!("{} / {}", overview.lists.len(), overview.max_lists),
                },
            ],
            blocks: blocks
                .map(|blocks| blocks.blocks)
                .unwrap_or_default()
                .into_iter()
                .map(|block| BlockRow {
                    channel: channel(&block.channel_id),
                    sanction: block.sanction,
                    found: if block.kind == "OCR" {
                        text("vis_history_ocr")
                    } else {
                        format!(
                            "{} · {}",
                            text("vis_history_catalog"),
                            percent(block.similarity.unwrap_or(0.0))
                        )
                    },
                    when: ago(&block.created_at),
                    author: block.author_id,
                })
                .collect(),
            reviews: overview
                .reviews
                .iter()
                .map(|review| ReviewCard {
                    id: review.id.clone(),
                    thumb: review.thumb.clone().unwrap_or_default(),
                    score: percent(review.score),
                    list: list_name(&review.list_id)
                        .map(|name| text_with("vis_from_list", &[("name", &name)]))
                        .unwrap_or_default(),
                    author: review.author_id.clone(),
                    place: format!(
                        "{} · {}",
                        channel(&review.channel_id),
                        ago(&review.created_at)
                    ),
                })
                .collect(),
            catalog: CatalogRow {
                href: format!("{page}?list=server"),
                count: text_with(
                    "vis_image_count",
                    &[("count", &overview.guild_catalog_count.to_string())],
                ),
                is_open: opened_id.as_deref() == Some("server"),
            },
            can_create: overview.lists.len() < overview.max_lists,
            create_placeholder: text(if overview.lists.len() < overview.max_lists {
                "vis_new_list_ph"
            } else {
                "vis_max_lists"
            }),
            created: text_with("vis_list_created", &[("name", "{list.name}")]),
            lists: overview
                .lists
                .iter()
                .map(|list| ListRow::of(list, page, opened_id.as_deref(), channels))
                .collect(),
            opened: opened.map(|(id, images)| {
                let name = overview
                    .lists
                    .iter()
                    .find(|list| list.id == id)
                    .map(|list| list.name.clone());
                Opened {
                    title: name.map_or_else(
                        || text("vis_catalog_images"),
                        |name| text_with("vis_list_images", &[("name", &name)]),
                    ),
                    drop_hint: text_with("vis_drop_hint", &[("count", &UPLOAD_BATCH.to_string())]),
                    images: images
                        .map(|images| images.images)
                        .unwrap_or_default()
                        .into_iter()
                        .map(ImageCard::of)
                        .collect(),
                    list_id: if id == "server" {
                        "null".to_string()
                    } else {
                        json!(id).to_string()
                    },
                }
            }),
        }
    }
}

impl ListRow {
    fn of(list: &List, page: &str, opened: Option<&str>, channels: &[Choice]) -> Self {
        let review = list.review_channel_id.as_deref().unwrap_or_default();
        let sanction = list.sanction.as_deref().unwrap_or_default();
        let none = |label: &str, picked: bool| Pick {
            value: String::new(),
            label: text(label),
            picked,
            when: None,
        };
        let mut channel_picks = vec![none("common_none", review.is_empty())];
        channel_picks.extend(channels.iter().map(|channel| Pick {
            value: channel.id.clone(),
            label: channel.name.clone(),
            picked: channel.id == review,
            when: None,
        }));
        let mut sanctions = vec![none("vis_default_sanction", sanction.is_empty())];
        sanctions.extend(VISION_SANCTIONS.iter().map(|(value, label)| Pick {
            value: sea_orm::Iden::to_string(value),
            label: label_of(label),
            picked: *value == sanction,
            when: None,
        }));
        let saved = list
            .duration_min
            .map(|minutes| minutes.to_string())
            .unwrap_or_default();
        let mut durations = durations(&saved, "sanction");
        for option in &mut durations {
            if let Some(when) = option.when.as_mut() {
                when.follow(sanction);
            }
        }
        Self {
            href: format!("{page}?list={}", list.id),
            details: format!(
                "{} · {}",
                text_with(
                    "vis_image_count",
                    &[("count", &list.image_count.to_string())]
                ),
                if review.is_empty() {
                    text("vis_review_none")
                } else {
                    text_with(
                        "vis_review_in",
                        &[("channel", &channel_name(review, channels))],
                    )
                }
            ),
            enabled: list.enabled,
            is_open: opened == Some(list.id.as_str()),
            delete_confirm: format!(
                "{}\n\n{}",
                text_with("vis_delete_list_title", &[("name", &list.name)]),
                text_with(
                    "vis_delete_list_desc",
                    &[("count", &list.image_count.to_string())]
                )
            ),
            channels: channel_picks,
            sanctions,
            durations,
            shows_duration: matches!(sanction, "TIMEOUT" | "BAN" | "JAIL"),
            id: list.id.clone(),
            name: list.name.clone(),
        }
    }
}

impl ImageCard {
    fn of(image: Image) -> Self {
        let is_allowed = image.status == "ALLOWED";
        let origin = if image.parent_id.is_some() {
            text("vis_src_variant")
        } else {
            match image.source.as_str() {
                "HONEYPOT" => "Honeypot".to_string(),
                "REVIEW" => text("vis_src_confirmed"),
                "DISMISSED" => text("vis_src_dismissed"),
                _ => text("vis_src_added"),
            }
        };
        Self {
            origin: format!(
                "{origin} · {}",
                text_with("vis_hits", &[("count", &image.hits.to_string())])
            ),
            name: image.filename.unwrap_or_else(|| text("vis_unnamed")),
            thumb: image.thumb.unwrap_or_default(),
            flip: json!({ "status": if is_allowed { "BLOCKED" } else { "ALLOWED" } }).to_string(),
            flip_label: text(if is_allowed { "vis_ban" } else { "vis_allow" }),
            is_allowed,
            id: image.id,
        }
    }
}
