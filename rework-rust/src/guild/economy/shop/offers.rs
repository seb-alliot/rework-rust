//! `POST /api/shop-admin/{guild_id}/offers/reorder` and
//! `DELETE /api/shop-admin/{guild_id}/offers/{offer_id}`.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::{Condition, TransactionTrait};

use super::{MOST_OFFERS, enter};
use crate::{
    common::{db::now, request::JsonBody, response::Failure},
    entities::{
        shop_offer as offer,
        shop_subscription::{self as subscription, ShopSubscriptionStatus},
    },
    guild::access::Own,
};

#[derive(Deserialize)]
pub struct OfferInPath {
    pub(super) offer_id: String,
}

/// `POST /offers/reorder`: the offers in the order of the `ids` sent. An
/// offer of another server stays where it is.
pub async fn reorder(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let ids = body
        .get("ids")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .take(MOST_OFFERS);

    let transaction = db.begin().await?;
    for (place, id) in ids.enumerate() {
        offer::Entity::update_many()
            .col_expr(offer::Column::SortOrder, Expr::value(place as i32))
            .col_expr(offer::Column::UpdatedAt, Expr::value(now()))
            .filter(offer::Column::Id.eq(id))
            .filter(offer::Column::GuildId.eq(data_id.as_str()))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `DELETE /offers/{offer_id}`. An offer with running subscriptions is only
/// hidden: its subscribers go to the end of the period they paid for.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(OfferInPath { offer_id }): Path<OfferInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let removed = json!({ "ok": true, "result": "deleted" });
    let found = offer::Entity::find_by_id(offer_id.as_str())
        .filter(offer::Column::GuildId.eq(data_id))
        .one(db)
        .await?;
    if found.is_none() {
        return Ok(Json(removed).into_response());
    }

    let running = Condition::any()
        .add(subscription::Column::Status.eq(ShopSubscriptionStatus::Active))
        .add(subscription::Column::Status.eq(ShopSubscriptionStatus::Grace));
    let ending = subscription::Entity::update_many()
        .col_expr(subscription::Column::CancelAtPeriodEnd, Expr::value(true))
        .col_expr(subscription::Column::UpdatedAt, Expr::value(now()))
        .filter(subscription::Column::OfferId.eq(offer_id.as_str()))
        .filter(running)
        .exec(db)
        .await?
        .rows_affected;
    if ending > 0 {
        offer::ActiveModel {
            id: Set(offer_id),
            enabled: Set(false),
            ..Default::default()
        }
        .update(db)
        .await?;
        return Ok(Json(json!({ "ok": true, "result": "disabled" })).into_response());
    }
    offer::Entity::delete_by_id(offer_id).exec(db).await?;
    Ok(Json(removed).into_response())
}
