//! Buying a listing at its price, or an auction at the price that ends it.
use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait},
};

use super::{hold, hold_players, mark, rules::tax_on, rules_of, show_on_site};
use base_database::db::now;
use entities_settings::{
    marketplace_listing::{ListingStatus, ListingType, Model},
    marketplace_transaction as sale,
};
use guild_economy::marketplace::{
    closing::{deliver, is_known, refund},
    notices::{self, News, Notice},
};
use guild_progression::{
    coins,
    players::Playing,
    refusals::{Refusal, Stopped},
};

/// Buys it; gives what was paid.
pub async fn buy(buyer: &impl Playing, listing_id: &str) -> Result<i32, Stopped> {
    let gone = || Refusal::of("mkt_err_listing_gone_or_sold", &[]);
    let poor = || Refusal::of("mkt_err_funds", &[]);
    let (db, data_id, buyer_id) = (buyer.db(), buyer.data_id(), buyer.user_id());
    let transaction = db.begin().await?;
    let listing = hold(&transaction, data_id, listing_id).await?;
    let listing = listing.ok_or_else(gone)?;
    let price = match listing.kind {
        ListingType::Auction => listing.buyout_price,
        ListingType::FixedPrice => Some(listing.price),
    };
    let price = price.filter(|price| *price > 0).ok_or_else(gone)?;
    if listing.seller_id == buyer_id {
        return Err(Refusal::of("mkt_err_own_listing_buy", &[]).into());
    }
    if listing.expires_at < now() {
        return Err(Refusal::of("mkt_err_listing_expired", &[]).into());
    }
    let mut people = vec![buyer_id, listing.seller_id.as_str()];
    people.extend(listing.bidder_id.as_deref());
    let players = hold_players(&transaction, data_id, people).await?;
    let known = |user_id: &str| players.iter().find(|player| player.user_id == user_id);
    let profile = known(buyer_id).ok_or_else(poor)?;
    // Without anything to give, or anybody to pay, there is no sale.
    if known(&listing.seller_id).is_none() || !is_known(&transaction, &listing.item_id).await? {
        return Err(gone().into());
    }
    // Before the payment: the buyer may be the best bidder, whose bid counts.
    let is_refunded = refund(&transaction, &listing).await?;
    if !coins::pay(&transaction, data_id, buyer_id, i64::from(price)).await? {
        return Err(poor().into());
    }
    deliver(&transaction, &profile.id, &listing).await?;
    let tax = conclude(&transaction, &listing, buyer_id, price).await?;
    transaction.commit().await?;

    show_on_site(buyer.guild_id());
    let is_lost = is_refunded && listing.bidder_id.as_deref() != Some(buyer_id);
    let lost = is_lost.then(|| Notice::of(listing.clone(), News::BidLost));
    let sold = News::Sold {
        buyer_id: buyer_id.to_string(),
        price,
        tax,
    };
    let told = [Notice::of(listing, sold)].into_iter().chain(lost);
    notices::tell(db, buyer.guild_id(), data_id, told.collect());
    Ok(price)
}

/// Pays the seller, less what the market keeps, and writes the sale; gives what was kept.
pub(super) async fn conclude(
    transaction: &DatabaseTransaction,
    listing: &Model,
    buyer_id: &str,
    price: i32,
) -> Result<i32, DbErr> {
    let data_id = listing.guild_id.as_str();
    let tax = tax_on(price, &rules_of(transaction, data_id).await?);
    let earned = i64::from(price - tax);
    coins::give(transaction, data_id, &listing.seller_id, earned).await?;
    let row = sale::ActiveModel {
        guild_id: Set(listing.guild_id.clone()),
        listing_id: Set(listing.id.clone()),
        seller_id: Set(listing.seller_id.clone()),
        buyer_id: Set(buyer_id.to_string()),
        item_id: Set(listing.item_id.clone()),
        quantity: Set(listing.quantity),
        price: Set(price),
        tax: Set(Some(tax)),
        upgrade: Set(listing.upgrade),
        ..Default::default()
    };
    row.insert(transaction).await?;
    mark(transaction, listing, ListingStatus::Sold).await?;
    Ok(tax)
}
