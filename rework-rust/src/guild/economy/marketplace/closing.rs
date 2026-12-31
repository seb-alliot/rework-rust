//! What an ended listing gives back: the item to who sold it, the bid to who made it.
use runique::{
    prelude::*,
    sea_orm::{Condition, ExprTrait},
};
use sea_query::SimpleExpr;

use base_database::db::now;
use entities_games::{rpg_item as item, rpg_item_instance as copy, rpg_profile as player};
use entities_settings::marketplace_listing::{ActiveModel, Column, Entity, ListingStatus, Model};
use guild_progression::players::bag::Bag;
use guild_rpg::characters::enchantments;

fn cancelled() -> ActiveModel {
    ActiveModel {
        status: Set(ListingStatus::Cancelled),
        updated_at: Set(now()),
        ..Default::default()
    }
}

/// Ends the listing if it still is as it was read; `false` when it is already over, or when
/// another bid came since: that one would be lost.
pub(super) async fn cancel(db: &impl ConnectionTrait, listing: &Model) -> Result<bool, DbErr> {
    let same_bid = Condition::all()
        .add(match listing.current_bid {
            Some(bid) => Column::CurrentBid.eq(bid),
            None => Column::CurrentBid.is_null(),
        })
        .add(match &listing.bidder_id {
            Some(bidder) => Column::BidderId.eq(bidder.as_str()),
            None => Column::BidderId.is_null(),
        });
    let ended = Entity::update_many()
        .set(cancelled())
        .filter(Column::Id.eq(listing.id.as_str()))
        .filter(Column::Status.eq(ListingStatus::Active))
        .filter(same_bid)
        .exec(db)
        .await?;
    Ok(ended.rows_affected > 0)
}

/// Gives the bidder their coins back; `false` when nobody made a bid.
pub(super) async fn refund(db: &impl ConnectionTrait, listing: &Model) -> Result<bool, DbErr> {
    let (Some(bidder), Some(bid)) = (&listing.bidder_id, listing.current_bid) else {
        return Ok(false);
    };
    if bid == 0 {
        return Ok(false);
    }
    let balance = player::Column::Balance;
    player::Entity::update_many()
        .col_expr(balance, Expr::col(balance).add(bid))
        .col_expr(player::Column::UpdatedAt, Expr::value(now()))
        .filter(player::Column::GuildId.eq(listing.guild_id.as_str()))
        .filter(player::Column::UserId.eq(bidder.as_str()))
        .exec(db)
        .await?;
    Ok(true)
}

/// Puts what was on sale back in the bag of the seller. A forged copy keeps what was done
/// to it. An item since removed, or a player who left the game, gets nothing.
pub(super) async fn give_back(db: &impl ConnectionTrait, listing: &Model) -> Result<(), DbErr> {
    let seller = search!(player::Entity =>
        GuildId eq listing.guild_id.as_str(), UserId eq listing.seller_id.as_str())
    .into_select()
    .select_only()
    .column(player::Column::Id)
    .into_tuple::<String>()
    .one(db)
    .await?;
    let Some(seller) = seller else {
        return Ok(());
    };
    let item_id = listing.item_id.as_str();
    let known = item::Entity::find_by_id(item_id)
        .select_only()
        .column(item::Column::Id)
        .into_tuple::<String>()
        .one(db)
        .await?;
    if known.is_none() {
        tracing::warn!(item_id, "objet du marché supprimé : non rendu");
        return Ok(());
    }
    let bag = seller.as_str();
    bag.put(db, item_id, listing.quantity).await?;
    let enchantments = enchantments::cleaned(&listing.enchants);
    if listing.upgrade <= 0 && enchantments.is_empty() {
        return Ok(());
    }
    for _ in 0..listing.quantity {
        let forged = copy::ActiveModel {
            rpg_profile_id: Set(seller.clone()),
            item_id: Set(item_id.to_string()),
            upgrade: Set(listing.upgrade),
            enchants: Set(enchantments.clone().into()),
            ..Default::default()
        };
        forged.insert(db).await?;
    }
    Ok(())
}

/// Ends the listings of items about to be removed, those `is_removed` tells of. Nothing is
/// left to give the sellers, but each bid goes back. Gives the listings that had one.
pub(crate) async fn close_unsellable(
    db: &impl ConnectionTrait,
    is_removed: SimpleExpr,
) -> Result<Vec<Model>, DbErr> {
    let open = Entity::find()
        .filter(Column::Status.eq(ListingStatus::Active))
        .filter(is_removed)
        .all(db)
        .await?;
    let mut refunded = Vec::new();
    for listing in open {
        if cancel(db, &listing).await? && refund(db, &listing).await? {
            refunded.push(listing);
        }
    }
    Ok(refunded)
}

/// Ends every listing of a server whose players start again: neither the items nor the
/// coins of before come back.
pub(crate) async fn close_all(db: &impl ConnectionTrait, data_id: &str) -> Result<(), DbErr> {
    Entity::update_many()
        .set(cancelled())
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(ListingStatus::Active))
        .exec(db)
        .await?;
    Ok(())
}
