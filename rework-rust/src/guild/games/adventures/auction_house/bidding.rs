//! Bidding on an auction: the coins are taken at once, and those of the last bidder go back.
use runique::{
    prelude::*,
    sea_orm::{ActiveValue::Unchanged, TransactionTrait},
};

use super::{
    hold, hold_players,
    rules::{end_after_bid, minimum_bid},
    rules_of, show_on_site,
};
use base_database::db::now;
use entities_settings::marketplace_listing::{ActiveModel, ListingType};
use guild_economy::marketplace::{
    closing::refund,
    notices::{self, News, Notice},
};
use guild_progression::{
    coins,
    players::Playing,
    refusals::{Refusal, Stopped},
};

pub async fn bid(bidder: &impl Playing, listing_id: &str, amount: i64) -> Result<(), Stopped> {
    let poor = || Refusal::of("mkt_err_funds", &[]);
    let (db, data_id, bidder_id) = (bidder.db(), bidder.data_id(), bidder.user_id());
    let transaction = db.begin().await?;
    let listing = hold(&transaction, data_id, listing_id).await?;
    let auction = listing.filter(|listing| listing.kind == ListingType::Auction);
    let listing = auction.ok_or_else(|| Refusal::of("mkt_err_auction_missing", &[]))?;
    if listing.seller_id == bidder_id {
        return Err(Refusal::of("mkt_err_own_listing_bid", &[]).into());
    }
    if listing.expires_at < now() {
        return Err(Refusal::of("mkt_err_auction_expired", &[]).into());
    }
    let rules = rules_of(&transaction, data_id).await?;
    let least = i64::from(minimum_bid(&listing, &rules));
    let buyout = listing.buyout_price.filter(|price| *price > 0);
    if let Some(price) = buyout.map(i64::from)
        && Ord::max(amount, least) >= price
    {
        return Err(Refusal::counting("mkt_err_bid_buyout", &[("price", price)]).into());
    }
    if amount < least {
        return Err(Refusal::counting("mkt_err_bid_min", &[("min", least)]).into());
    }
    // Nobody has more coins than the column holds.
    let written = i32::try_from(amount).map_err(|_| poor())?;

    let mut people = vec![bidder_id];
    people.extend(listing.bidder_id.as_deref());
    hold_players(&transaction, data_id, people).await?;
    if !coins::pay(&transaction, data_id, bidder_id, amount).await? {
        return Err(poor().into());
    }
    let is_refunded = refund(&transaction, &listing).await?;
    let row = ActiveModel {
        id: Unchanged(listing.id.clone()),
        current_bid: Set(Some(written)),
        bidder_id: Set(Some(bidder_id.to_string())),
        expires_at: Set(end_after_bid(&listing, &rules)),
        ..Default::default()
    };
    row.update(&transaction).await?;
    transaction.commit().await?;

    show_on_site(bidder.guild_id());
    if is_refunded && listing.bidder_id.as_deref() != Some(bidder_id) {
        let told = vec![Notice::of(listing, News::Outbid)];
        notices::tell(db, bidder.guild_id(), data_id, told);
    }
    Ok(())
}
