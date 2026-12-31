//! What the players sell to each other (`marketplaceService.ts`): `/market`, the site, and
//! the end of the listings.
//!
//! Whatever changes a listing holds its row first, then every character it touches, always
//! in the same order: a bid, a purchase and a withdrawal never cross.
mod bidding;
mod buying;
mod ending;
mod rules;
mod sellable;
mod selling;
pub mod stall;

pub use self::{
    bidding::bid,
    buying::buy,
    ending::{close_after_reset, close_of_deleted, end_those_due},
    rules::{Suggested, minimum_bid, suggested_price},
    sellable::{Sellable, sellable_pieces},
    selling::{Lot, put_up, withdraw},
};

use runique::{prelude::*, sea_orm::DatabaseTransaction};

use base_bot::told::after_write::tell_site;
use base_database::db::now;
use entities_games::{economy_config, rpg_profile as player};
use entities_settings::marketplace_listing::{ActiveModel, Column, Entity, ListingStatus, Model};
use guild_economy::marketplace::{MARKET_BLOCK, settings::MarketSettings};
use guild_progression::players::Playing;

/// The listing while it is open, held until the transaction ends.
async fn hold(
    transaction: &DatabaseTransaction,
    data_id: &str,
    listing_id: &str,
) -> Result<Option<Model>, DbErr> {
    search!(Entity =>
        Id eq listing_id, GuildId eq data_id, Status eq ListingStatus::Active)
    .into_select()
    .lock_exclusive()
    .one(transaction)
    .await
}

/// The characters of these members, held until the transaction ends.
async fn hold_players(
    transaction: &DatabaseTransaction,
    data_id: &str,
    user_ids: Vec<&str>,
) -> Result<Vec<player::Model>, DbErr> {
    search!(player::Entity => GuildId eq data_id, UserId in (user_ids), asc Id)
        .into_select()
        .lock_exclusive()
        .all(transaction)
        .await
}

/// The rules of the market as they are now: never half of a change made meanwhile.
async fn rules_of(db: &impl ConnectionTrait, data_id: &str) -> Result<MarketSettings, DbErr> {
    let settings = economy_config::Entity::find_by_id(data_id).one(db).await?;
    let settings =
        settings.ok_or_else(|| DbErr::RecordNotFound(format!("economy_configs {data_id}")))?;
    Ok(settings.into())
}

/// Brings the site up to date.
fn show_on_site(guild_id: &str) {
    tell_site(guild_id, MARKET_BLOCK);
}

/// Whether the player takes the private messages of the market.
pub async fn take_private_news(player: &impl Playing, takes: bool) -> Result<(), DbErr> {
    let row = player::ActiveModel {
        market_dm_enabled: Set(takes),
        updated_at: Set(now()),
        ..Default::default()
    };
    player::Entity::update_many()
        .set(row)
        .filter(player::Column::GuildId.eq(player.data_id()))
        .filter(player::Column::UserId.eq(player.user_id()))
        .exec(player.db())
        .await?;
    Ok(())
}

/// Ends the listing, which is held.
async fn mark(
    transaction: &DatabaseTransaction,
    listing: &Model,
    status: ListingStatus,
) -> Result<(), DbErr> {
    let ended = ActiveModel {
        status: Set(status),
        updated_at: Set(now()),
        ..Default::default()
    };
    Entity::update_many()
        .set(ended)
        .filter(Column::Id.eq(listing.id.as_str()))
        .exec(transaction)
        .await?;
    Ok(())
}
