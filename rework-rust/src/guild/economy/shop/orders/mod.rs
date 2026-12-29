//! `POST /api/shop-admin/{guild_id}/orders/{order_id}/decide`: the staff
//! delivers an order that waits for it, or refuses it and gives the coins back.
mod delivery;
mod told;

use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::{serde_json::json, *},
    utils::aliases::ADb,
};
use sea_query::ExprTrait;

use super::{enter, refused};
use base_bot::told::{
    after_write::tell_site,
    business_events::{BusinessEvent, announce},
};
use base_database::db::now;
use base_discord::server_content::server;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::is_row_id, sent_values::cut_text};
use entities_games::{
    shop_offer as offer,
    shop_order::{ActiveModel, Column, Entity, Model, ShopOfferKind, ShopOrderStatus},
    shop_promo_code as code,
};
use guild_core::access::Own;
use guild_progression::coins;
use told::Told;

const LONGEST_REASON: usize = 500;
const NOT_DELIVERED: &str = "delivery_failed";

#[derive(Deserialize)]
pub struct OrderInPath {
    order_id: String,
}

/// `{ approve, reason }`: anything but `true` refuses the order.
pub async fn decide(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(OrderInPath { order_id }): Path<OrderInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let missing = || refused(StatusCode::NOT_FOUND, "order_missing");
    if !is_row_id(&order_id) {
        return Err(missing());
    }
    let order = search!(Entity => Id eq order_id, GuildId eq data_id)
        .first(db)
        .await?
        .ok_or_else(missing)?;
    if order.status != ShopOrderStatus::Pending {
        return Err(decided());
    }

    let (guild_id, staff_id) = (&member.guild_id, &member.session.user_id);
    let reason = body["reason"].as_str().unwrap_or_default().trim();
    let is_approved = body["approve"].as_bool() == Some(true);
    let status = if is_approved {
        approve(&engine, guild_id, &order, staff_id).await?;
        ShopOrderStatus::Completed
    } else {
        refuse(db, guild_id, &order, staff_id, reason).await?;
        ShopOrderStatus::Refused
    };
    let status = status.db_value();
    let told = Told {
        guild_id: guild_id.clone(),
        order,
        reason: (!is_approved).then(|| reason.to_string()),
    };
    told.in_background(&engine);
    Ok(Json(json!({ "ok": true, "status": status })).into_response())
}

fn decided() -> Failure {
    refused(StatusCode::CONFLICT, "order_decided")
}

/// Gives the coins back, and tells the modules that follow the shop.
async fn refuse(
    db: &ADb,
    guild_id: &str,
    order: &Model,
    staff_id: &str,
    reason: &str,
) -> Result<(), Failure> {
    let kept = if reason.is_empty() { "refused" } else { reason };
    if !refund(db, order, ShopOrderStatus::Pending, kept, staff_id).await? {
        return Err(decided());
    }
    let event = BusinessEvent::ShopOrderRefused {
        order_id: order.id.clone(),
        offer_name: order.offer_name.clone(),
        buyer_id: order.buyer_id.clone(),
        recipient_id: order.recipient_id.clone(),
        staff_id: staff_id.to_string(),
        price: i64::from(order.price),
        reason: reason.to_string(),
    };
    announce(guild_id, &event);
    tell_visitors(guild_id, order);
    Ok(())
}

/// Delivers the order. What can't be delivered is refused, and paid back.
async fn approve(
    engine: &AEngine,
    guild_id: &str,
    order: &Model,
    staff_id: &str,
) -> Result<(), Failure> {
    let db = &engine.db;
    let recipient = server::member(guild_id, &order.recipient_id).await?;
    let offer = match &order.offer_id {
        Some(id) => offer::Entity::find_by_id(id.as_str()).one(db).await?,
        None => None,
    };
    let is_deliverable = offer.is_some() || order.kind == ShopOfferKind::Custom;
    if recipient.is_none() || !is_deliverable {
        return Err(not_delivered(db, order, ShopOrderStatus::Pending, staff_id).await?);
    }

    // The order is taken first: of two people of the staff who approve it at
    // once, only one delivers it.
    let taken = Entity::update_many()
        .set(ActiveModel {
            status: Set(ShopOrderStatus::Completed),
            decided_by: Set(Some(staff_id.to_string())),
            decided_at: Set(Some(now())),
            ..Default::default()
        })
        .filter(Column::Id.eq(order.id.as_str()))
        .filter(Column::Status.eq(ShopOrderStatus::Pending))
        .exec(db)
        .await?;
    if taken.rows_affected == 0 {
        return Err(decided());
    }
    if let Some(offer) = &offer
        && let Err(error) = delivery::deliver(engine, guild_id, offer, order).await
    {
        let order_id = &order.id;
        tracing::warn!(
            ?error,
            guild_id,
            order_id,
            "commande non livrée, remboursée"
        );
        return Err(not_delivered(db, order, ShopOrderStatus::Completed, staff_id).await?);
    }

    let event = BusinessEvent::ShopOrderCompleted {
        order_id: order.id.clone(),
        offer_name: order.offer_name.clone(),
        buyer_id: order.buyer_id.clone(),
        recipient_id: order.recipient_id.clone(),
        price: i64::from(order.price),
    };
    announce(guild_id, &event);
    tell_visitors(guild_id, order);
    Ok(())
}

/// Pays back the order nobody could deliver; gives what to answer.
async fn not_delivered(
    db: &ADb,
    order: &Model,
    held: ShopOrderStatus,
    staff_id: &str,
) -> Result<Failure, DbErr> {
    let is_refunded = refund(db, order, held, NOT_DELIVERED, staff_id).await?;
    Ok(if is_refunded {
        refused(StatusCode::BAD_REQUEST, NOT_DELIVERED)
    } else {
        decided()
    })
}

/// Refuses the order while it is still `held`: the buyer has their coins back,
/// the shop its copy, the promo code its use. `false` when someone decided on
/// it meanwhile, and nothing changes.
async fn refund(
    db: &ADb,
    order: &Model,
    held: ShopOrderStatus,
    reason: &str,
    staff_id: &str,
) -> Result<bool, DbErr> {
    let transaction = db.begin().await?;
    let changed = Entity::update_many()
        .set(ActiveModel {
            status: Set(ShopOrderStatus::Refused),
            refusal_reason: Set(Some(cut_text(reason, LONGEST_REASON).to_string())),
            decided_by: Set(Some(staff_id.to_string())),
            decided_at: Set(Some(now())),
            ..Default::default()
        })
        .filter(Column::Id.eq(order.id.as_str()))
        .filter(Column::Status.eq(held))
        .exec(&transaction)
        .await?;
    if changed.rows_affected == 0 {
        return Ok(false);
    }
    let price = i64::from(order.price);
    coins::give(&transaction, &order.guild_id, &order.buyer_id, price).await?;
    if let Some(offer_id) = &order.offer_id {
        let stock = offer::Column::Stock;
        offer::Entity::update_many()
            .col_expr(stock, Expr::col(stock).add(1))
            .filter(offer::Column::Id.eq(offer_id.as_str()))
            .filter(stock.is_not_null())
            .exec(&transaction)
            .await?;
    }
    if let Some(code_id) = &order.promo_code_id {
        let uses = code::Column::Uses;
        code::Entity::update_many()
            .col_expr(uses, Expr::col(uses).sub(1))
            .filter(code::Column::Id.eq(code_id.as_str()))
            .filter(uses.gt(0))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(true)
}

/// The website of the server shows the shop, and to each member their orders.
fn tell_visitors(guild_id: &str, order: &Model) {
    tell_site(guild_id, "module:shop");
    tell_site(guild_id, format!("user:{}", order.buyer_id));
    if order.recipient_id != order.buyer_id {
        tell_site(guild_id, format!("user:{}", order.recipient_id));
    }
}
