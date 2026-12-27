//! Kotbo Vision (`VisionPanel.svelte`): what it blocked, the images it doubts,
//! the lists of the server and their images. The list opened is `?list=` of the
//! address, `server` being the server's own catalog.
mod bot_answers;
mod lists;

use runique::prelude::{serde_json, *};

use lists::{ImageCard, ListRow, Opened};
use tools::{
    forms::form_choices::{Choice, channel_name},
    writing::translated_texts::{ago, text, text_with},
};

use bot_answers::Block;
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
        let Overview {
            lists,
            reviews,
            guild_catalog_count,
            global_catalog_count,
            blocked_total,
            max_lists,
        } = overview;
        let name_of = |id: &str| {
            let list = lists.iter().find(|list| list.id == id);
            list.map(|list| list.name.as_str())
        };
        let opened_id = opened.as_ref().map(|(id, _)| id.as_str());
        let is_full = lists.len() >= max_lists;
        let rows = lists.iter();
        let rows = rows.map(|list| ListRow::of(list, page, opened_id, channels));
        let rows = rows.collect();
        let catalog = CatalogRow {
            href: format!("{page}?list=server"),
            count: text_with(
                "vis_image_count",
                &[("count", &guild_catalog_count.to_string())],
            ),
            is_open: opened_id == Some("server"),
        };
        Self {
            stats: vec![
                Stat {
                    label: text("vis_stat_blocked"),
                    value: blocked_total.to_string(),
                },
                Stat {
                    label: text("vis_stat_global"),
                    value: global_catalog_count.to_string(),
                },
                Stat {
                    label: text("vis_server_catalog"),
                    value: guild_catalog_count.to_string(),
                },
                Stat {
                    label: text("vis_stat_lists"),
                    value: format!("{} / {}", lists.len(), max_lists),
                },
            ],
            blocks: blocks
                .into_iter()
                .flat_map(|blocks| blocks.blocks)
                .map(|block| BlockRow::of(block, channels))
                .collect(),
            reviews: reviews
                .into_iter()
                .map(|review| ReviewCard {
                    id: review.id,
                    thumb: review.thumb.unwrap_or_default(),
                    score: percent(review.score),
                    list: review.list_id.as_deref().map_or_else(String::new, |id| {
                        text_with("vis_from_list", &[("name", name_of(id).unwrap_or("?"))])
                    }),
                    author: review.author_id,
                    place: format!(
                        "{} · {}",
                        channel_name(&review.channel_id, channels),
                        ago(&review.created_at)
                    ),
                })
                .collect(),
            catalog,
            can_create: !is_full,
            create_placeholder: text(if is_full {
                "vis_max_lists"
            } else {
                "vis_new_list_ph"
            }),
            lists: rows,
            opened: opened.map(|(id, images)| Opened {
                title: name_of(&id).map_or_else(
                    || text("vis_catalog_images"),
                    |name| text_with("vis_list_images", &[("name", name)]),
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
                    serde_json::to_string(&id).unwrap_or_default()
                },
                id,
            }),
        }
    }
}

fn percent(value: f64) -> String {
    format!("{} %", (value * 100.0).round())
}

impl BlockRow {
    fn of(block: Block, channels: &[Choice]) -> Self {
        Self {
            channel: channel_name(&block.channel_id, channels),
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
        }
    }
}
