//! The end of the listings: their time is over, or what they sold is gone.
use runique::{
    aliases::ADb,
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait},
};

use super::{buying::conclude, hold, hold_players, mark, show_on_site};
use base_database::db::now;
use entities_settings::marketplace_listing::{Column, Entity, ListingStatus, ListingType, Model};
use guild_economy::marketplace::{
    closing::{close_all, close_unsellable, deliver, give_back, is_known, refund},
    notices::{self, News, Notice},
};
use guild_progression::game_settings;

/// Ends the listings whose time is over, on the servers this bot serves. Where the market
/// is closed nothing is sold, and everybody gets their own back.
pub async fn end_those_due<Answer: Future<Output = Result<bool, DbErr>>>(
    db: &ADb,
    is_served: impl Fn(&str) -> bool,
    is_open: impl Fn(String) -> Answer,
) -> Result<(), DbErr> {
    let due: Vec<(String, String)> = search!(Entity =>
        Status eq ListingStatus::Active, ExpiresAt lt now(), asc ExpiresAt)
    .into_select()
    .select_only()
    .columns([Column::Id, Column::GuildId])
    .into_tuple()
    .all(db)
    .await?;
    for (listing_id, data_id) in due {
        if !is_served(&data_id) {
            continue;
        }
        let ended = match is_open(data_id.clone()).await {
            Ok(is_open) => end(db, &data_id, &listing_id, is_open).await,
            Err(error) => Err(error),
        };
        match ended {
            Ok(told) => notices::tell(db, &data_id, &data_id, told),
            Err(error) => tracing::error!(%error, listing_id, "annonce du marché non terminée"),
        }
    }
    Ok(())
}

/// Ends one of them; gives who is to be told.
async fn end(
    db: &ADb,
    data_id: &str,
    listing_id: &str,
    is_open: bool,
) -> Result<Vec<Notice>, DbErr> {
    // Written when the server never opened them: the sale reads the tax there.
    game_settings::of_server(db, data_id).await?;
    let transaction = db.begin().await?;
    let listing = hold(&transaction, data_id, listing_id).await?;
    // A bid at the last moment made it last longer.
    let Some(listing) = listing.filter(|listing| listing.expires_at <= now()) else {
        return Ok(Vec::new());
    };
    let bid = listing.current_bid.filter(|bid| *bid > 0);
    let told = match (listing.bidder_id.clone(), bid) {
        (Some(bidder_id), Some(bid)) if is_open && listing.kind == ListingType::Auction => {
            settle(&transaction, listing, bidder_id, bid).await?
        }
        _ => {
            let is_given_back = return_all(&transaction, &listing).await?;
            let told = (is_open && is_given_back).then(|| Notice::of(listing, News::Expired));
            told.into_iter().collect()
        }
    };
    transaction.commit().await?;
    Ok(told)
}

/// Gives the auction to its best bidder, who already paid.
async fn settle(
    transaction: &DatabaseTransaction,
    listing: Model,
    bidder_id: String,
    bid: i32,
) -> Result<Vec<Notice>, DbErr> {
    let people = vec![listing.seller_id.as_str(), bidder_id.as_str()];
    let players = hold_players(transaction, &listing.guild_id, people).await?;
    let known = |user_id: &str| players.iter().find(|player| player.user_id == user_id);
    if known(&listing.seller_id).is_none() || !is_known(transaction, &listing.item_id).await? {
        refund(transaction, &listing).await?;
        mark(transaction, &listing, ListingStatus::Expired).await?;
        let listing_id = listing.id.as_str();
        tracing::warn!(listing_id, "vendeur ou objet introuvable : mise rendue");
        return Ok(Vec::new());
    }
    match known(&bidder_id) {
        Some(winner) => {
            deliver(transaction, &winner.id, &listing).await?;
        }
        // They paid as they bid: the sale is still owed to the seller.
        None => {
            let listing_id = listing.id.as_str();
            tracing::warn!(listing_id, "acheteur introuvable : objet non remis");
        }
    }
    let tax = conclude(transaction, &listing, &bidder_id, bid).await?;
    let sold = News::Sold {
        buyer_id: bidder_id,
        price: bid,
        tax,
    };
    Ok(vec![
        Notice::of(listing.clone(), sold),
        Notice::of(listing, News::Won),
    ])
}

/// Gives the item back to the seller and the bid to the bidder; `false` when the seller got
/// nothing.
async fn return_all(transaction: &DatabaseTransaction, listing: &Model) -> Result<bool, DbErr> {
    let mut people = vec![listing.seller_id.as_str()];
    people.extend(listing.bidder_id.as_deref());
    hold_players(transaction, &listing.guild_id, people).await?;
    refund(transaction, listing).await?;
    mark(transaction, listing, ListingStatus::Expired).await?;
    give_back(transaction, listing).await
}

/// Ends the listings of items just deleted, named by their identifier: there is nothing to
/// give the sellers, but each bid goes back.
pub async fn close_of_deleted(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    names: HashMap<String, String>,
) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    let about = Column::ItemId.is_in(names.keys().map(String::as_str));
    let refunded = close_unsellable(&transaction, about).await?;
    transaction.commit().await?;
    show_on_site(guild_id);
    let told = refunded.into_iter().map(|listing| Notice {
        item_name: names.get(&listing.item_id).cloned(),
        listing,
        news: News::BidLost,
    });
    notices::tell(db, guild_id, data_id, told.collect());
    Ok(())
}

/// Ends every listing of a server whose players start again: nothing of before comes back.
pub async fn close_after_reset(db: &ADb, guild_id: &str, data_id: &str) -> Result<(), DbErr> {
    close_all(db, data_id).await?;
    show_on_site(guild_id);
    Ok(())
}
