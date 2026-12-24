//! Kotbo Vision (`VisionPanel.svelte`): what it blocked, the images it doubts,
//! the lists of the server and their images. The list opened is `?list=` of the
//! address, `server` being the server's own catalog.
mod bot_answers;
mod lists;

use runique::prelude::{serde_json::json, *};

use lists::{ImageCard, ListRow, Opened};
use pages_core::dashboard::shared::{
    forms::form_choices::{Choice, channel_name},
    writing::translated_texts::{ago, text, text_with},
};

pub use bot_answers::{Blocks, Images, Overview};

/// How many images are sent at once.
pub const UPLOAD_BATCH: usize = 25;

#[derive(Serialize)]
pub struct Panel {
    stats: Vec<Stat>,
    blocks: Vec<BlockRow>,
    reviews: Vec<ReviewCard>,
    catalog: CatalogRow,
    lists: Vec<ListRow>,
    can_create: bool,
    create_placeholder: String,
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
                    id,
                }
            }),
        }
    }
}
