//! `/raid-protection/vision`: the images the server forbids, grouped in
//! lists, those waiting for the staff to judge, and what was blocked.
//!
//! Every write stays with the bot: it keeps the catalogue in memory to
//! compare each image posted against it.
mod answers;

pub use answers::{BlocksAnswer, ImagesAnswer, ShownBlock, ShownImage, ShownReview, ShownVision};
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::Condition;

use crate::{Doing, enter};
use base::common::{
    web::{request::non_empty, response::Failure},
    writing::format::{is_discord_id, iso_date},
};
use entities_protection::{
    scam_image_hash as image, vision_block as block, vision_list as list, vision_review as review,
};
use guild_core::{access::Own, network::data_server};

/// The lists a server may keep, as the bot counts them.
const MOST_LISTS: u8 = 10;
const MOST_REVIEWS: u64 = 50;
const MOST_BLOCKS: u64 = 100;
const MOST_IMAGES: u64 = 300;
/// An image the catalogue forbids; `ALLOWED` once the staff cleared it.
const BLOCKED: &str = "BLOCKED";

/// `GET /raid-protection/vision`: the lists with how many images each
/// forbids, the reviews waiting, and the counters of the catalogue.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let data_id = data_id.as_str();
    let blocked_here = || {
        image::Entity::find()
            .filter(image::Column::GuildId.eq(data_id))
            .filter(image::Column::Status.eq(BLOCKED))
    };

    let (lists, by_list, reviews, outside_lists, everywhere, hits) = tokio::try_join!(
        list::Entity::find()
            .filter(list::Column::GuildId.eq(data_id))
            .order_by_asc(list::Column::CreatedAt)
            .all(db),
        blocked_here()
            .select_only()
            .column(image::Column::ListId)
            .column_as(image::Column::Id.count(), "count")
            .group_by(image::Column::ListId)
            .into_tuple::<(Option<String>, i64)>()
            .all(db),
        review::Entity::find()
            .filter(review::Column::GuildId.eq(data_id))
            .filter(review::Column::Status.eq("PENDING"))
            .order_by_desc(review::Column::CreatedAt)
            .limit(MOST_REVIEWS)
            .all(db),
        blocked_here()
            .filter(image::Column::ListId.is_null())
            .count(db),
        image::Entity::find()
            .filter(image::Column::GuildId.is_null())
            .filter(image::Column::Status.eq(BLOCKED))
            .count(db),
        image::Entity::find()
            .select_only()
            .column_as(image::Column::Hits.sum(), "hits")
            .filter(
                Condition::any()
                    .add(image::Column::GuildId.eq(data_id))
                    .add(image::Column::GuildId.is_null()),
            )
            .into_tuple::<Option<i64>>()
            .one(db),
    )?;

    let lists: Vec<_> = lists
        .iter()
        .map(|list| {
            let images = by_list
                .iter()
                .find(|(of, _)| of.as_deref() == Some(list.id.as_str()))
                .map_or(0, |(_, count)| *count);
            let mut shown = shown_list(list);
            shown["imageCount"] = images.into();
            shown
        })
        .collect();
    let reviews: Vec<_> = reviews.iter().map(shown_review).collect();
    let answer = ShownVision {
        lists,
        reviews,
        guild_catalog_count: outside_lists,
        global_catalog_count: everywhere,
        blocked_total: hits.flatten().unwrap_or(0),
        max_lists: MOST_LISTS,
    };
    Ok(Json(answer).into_response())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AskedBlocks {
    /// Only what this member posted.
    #[serde(default, deserialize_with = "non_empty")]
    author_id: Option<String>,
}

/// `GET /raid-protection/vision/blocks?authorId=`: the latest images blocked.
pub async fn read_blocks(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<AskedBlocks>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let mut blocks = block::Entity::find()
        .filter(block::Column::GuildId.eq(data_id))
        .order_by_desc(block::Column::CreatedAt)
        .limit(MOST_BLOCKS);
    // Anything but a Discord identifier is ignored, as in the bot.
    if let Some(author_id) = asked.author_id.as_deref().filter(|id| is_discord_id(id)) {
        blocks = blocks.filter(block::Column::AuthorId.eq(author_id));
    }
    let blocks = blocks.all(db).await?;
    let blocks: Vec<_> = blocks.iter().map(shown_block).collect();
    Ok(Json(BlocksAnswer { blocks }).into_response())
}

#[derive(Deserialize)]
pub struct AskedImages {
    /// A list, or `server` for the images outside any list.
    #[serde(default, deserialize_with = "non_empty")]
    list: Option<String>,
}

/// `GET /raid-protection/vision/images?list=`: the latest images of a list,
/// or of the server outside any list.
pub async fn read_images(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<AskedImages>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let images = image::Entity::find()
        .filter(image::Column::GuildId.eq(data_id))
        .order_by_desc(image::Column::CreatedAt)
        .limit(MOST_IMAGES);
    let images = match asked.list.as_deref().filter(|list| *list != "server") {
        Some(list_id) => images.filter(image::Column::ListId.eq(list_id)),
        None => images.filter(image::Column::ListId.is_null()),
    };
    let images = images.all(db).await?;
    let images: Vec<_> = images.iter().map(shown_image).collect();
    Ok(Json(ImagesAnswer { images }).into_response())
}

/// An image without its hashes: what the page needs to show it.
fn shown_image(image: &image::Model) -> ShownImage<'_> {
    ShownImage {
        id: &image.id,
        filename: image.filename.as_deref(),
        thumb: image.thumb.as_deref(),
        source: &image.source,
        status: &image.status,
        hits: image.hits,
        last_seen_at: image.last_seen_at.as_ref().map(iso_date),
        parent_id: image.parent_id.as_deref(),
        created_at: iso_date(&image.created_at),
        added_by: image.added_by.as_deref(),
    }
}

fn shown_list(list: &list::Model) -> Value {
    json!({
        "id": list.id,
        "guildId": list.guild_id,
        "name": list.name,
        "enabled": list.enabled,
        "reviewChannelId": list.review_channel_id,
        "sanction": list.sanction,
        "durationMin": list.duration_min,
        "createdBy": list.created_by,
        "createdAt": iso_date(&list.created_at),
        "updatedAt": iso_date(&list.updated_at),
    })
}

fn shown_review(review: &review::Model) -> ShownReview<'_> {
    ShownReview {
        id: &review.id,
        guild_id: &review.guild_id,
        list_id: review.list_id.as_deref(),
        match_id: review.match_id.as_deref(),
        score: review.score,
        author_id: &review.author_id,
        channel_id: &review.channel_id,
        message_id: review.message_id.as_deref(),
        sha256: &review.sha256,
        fingerprint: &review.fingerprint,
        thumb: review.thumb.as_deref(),
        status: &review.status,
        review_message_id: review.review_message_id.as_deref(),
        handled_by: review.handled_by.as_deref(),
        handled_at: review.handled_at.as_ref().map(iso_date),
        created_at: iso_date(&review.created_at),
    }
}

fn shown_block(block: &block::Model) -> ShownBlock<'_> {
    ShownBlock {
        id: &block.id,
        guild_id: &block.guild_id,
        author_id: &block.author_id,
        channel_id: &block.channel_id,
        list_id: block.list_id.as_deref(),
        match_id: block.match_id.as_deref(),
        kind: &block.kind,
        similarity: block.similarity,
        sanction: &block.sanction,
        reason: &block.reason,
        created_at: iso_date(&block.created_at),
    }
}
