//! `/raid-protection/vision`: the images the server forbids, grouped in
//! lists, those waiting for the staff to judge, and what was blocked.
//!
//! The lists and their images are written by the bot. A review is decided here, and the
//! pictures posted on Discord are compared here with the catalogue.
mod answers;
pub mod catalogue;
mod comparison;
mod fingerprint;
mod hashes;
pub mod learning;
pub mod matching;
pub mod pictures;
mod promotion;
mod qr_codes;
pub mod review_decisions;
pub mod sanction;
mod seed;
mod shades;
mod windows;

pub use answers::{
    BlocksAnswer, ImagesAnswer, ShownBlock, ShownImage, ShownList, ShownReview, ShownVision,
};
use runique::{
    prelude::*,
    sea_orm::{Condition, DerivePartialModel},
};
use sea_query::{Asterisk, Func};

use crate::{Doing, enter};
use base_web::{request::non_empty, response::Failure};
use base_writing::format::{is_discord_id, iso_date};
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
    let blocked_everywhere = Condition::all()
        .add(image::Column::GuildId.is_null())
        .add(image::Column::Status.eq(BLOCKED));

    let (lists, by_list, reviews, catalogue) = tokio::try_join!(
        search!(list::Entity => GuildId eq data_id, asc CreatedAt).all(db),
        image::Entity::find()
            .select_only()
            .column(image::Column::ListId)
            .column_as(image::Column::Id.count(), "count")
            .filter(image::Column::GuildId.eq(data_id))
            .filter(image::Column::Status.eq(BLOCKED))
            .group_by(image::Column::ListId)
            .into_tuple::<(Option<String>, i64)>()
            .all(db),
        search!(review::Entity => GuildId eq data_id, Status eq "PENDING", desc CreatedAt)
            .limit(MOST_REVIEWS)
            .all(db),
        image::Entity::find()
            .select_only()
            .column_as(image::Column::Hits.sum(), "hits")
            .expr_as(
                Func::count(Expr::col(Asterisk)).filter(blocked_everywhere),
                "everywhere",
            )
            .filter(
                Condition::any()
                    .add(image::Column::GuildId.eq(data_id))
                    .add(image::Column::GuildId.is_null()),
            )
            .into_tuple::<(Option<i64>, i64)>()
            .one(db),
    )?;

    let (hits, everywhere) = catalogue.unwrap_or_default();
    let by_list: HashMap<Option<&str>, i64> = by_list
        .iter()
        .map(|(list_id, images)| (list_id.as_deref(), *images))
        .collect();
    let images_of = |list_id: Option<&str>| by_list.get(&list_id).copied().unwrap_or(0);
    let lists: Vec<_> = lists
        .iter()
        .map(|list| shown_list(list, images_of(Some(&list.id))))
        .collect();
    let reviews: Vec<_> = reviews.iter().map(shown_review).collect();
    let answer = ShownVision {
        lists,
        reviews,
        guild_catalog_count: images_of(None).unsigned_abs(),
        global_catalog_count: everywhere.unsigned_abs(),
        blocked_total: hits.unwrap_or(0),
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
    let mut blocks =
        search!(block::Entity => GuildId eq data_id, desc CreatedAt).limit(MOST_BLOCKS);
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
    let images = search!(image::Entity => GuildId eq data_id, desc CreatedAt).limit(MOST_IMAGES);
    let images = match asked.list.as_deref().filter(|list| *list != "server") {
        Some(list_id) => images.filter(image::Column::ListId.eq(list_id)),
        None => images.filter(image::Column::ListId.is_null()),
    };
    let images = images
        .into_select()
        .into_partial_model::<Kept>()
        .all(db)
        .await?;
    let images: Vec<_> = images.iter().map(shown_image).collect();
    Ok(Json(ImagesAnswer { images }).into_response())
}

/// An image without its hashes nor the text read on it.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "image::Entity")]
struct Kept {
    id: String,
    filename: Option<String>,
    source: String,
    added_by: Option<String>,
    thumb: Option<String>,
    parent_id: Option<String>,
    status: String,
    hits: i32,
    last_seen_at: Option<NaiveDateTime>,
    created_at: NaiveDateTime,
}

/// What the page needs to show an image.
fn shown_image(image: &Kept) -> ShownImage<'_> {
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

fn shown_list(list: &list::Model, image_count: i64) -> ShownList<'_> {
    ShownList {
        id: &list.id,
        guild_id: &list.guild_id,
        name: &list.name,
        enabled: list.enabled,
        review_channel_id: list.review_channel_id.as_deref(),
        sanction: list.sanction.as_deref(),
        duration_min: list.duration_min,
        created_by: list.created_by.as_deref(),
        created_at: iso_date(&list.created_at),
        updated_at: iso_date(&list.updated_at),
        image_count,
    }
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
