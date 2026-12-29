//! `POST /api/shop-admin/{guild_id}/offers/reorder` and
//! `DELETE /api/shop-admin/{guild_id}/offers/{offer_id}`.
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::{Condition, TransactionTrait};
use runique::{prelude::*, utils::aliases::ADb};

use super::{MOST_OFFERS, enter};
use crate::answer_of;
use base_database::{db::now, places::numbered};
use base_web::{request::JsonBody, response::Failure};
use entities_games::{
    shop_offer as offer, shop_subscription as subscription,
    shop_subscription::ShopSubscriptionStatus,
};
use guild_core::access::Own;

#[derive(Deserialize)]
pub struct OfferInPath {
    pub(super) offer_id: String,
}

/// What the members may buy, in the order of the shop.
pub(super) async fn on_sale(db: &ADb, data_id: &str) -> Result<Vec<offer::Model>, DbErr> {
    search!(offer::Entity =>
        GuildId eq data_id, Enabled eq true, asc SortOrder, asc CreatedAt)
    .all(db)
    .await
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
    let places: Vec<(&str, i32)> = ids.zip(0..).collect();
    numbered::<offer::Entity>(
        offer::Column::Id,
        offer::Column::SortOrder,
        Some(offer::Column::UpdatedAt),
        &places,
    )
    .filter(offer::Column::GuildId.eq(data_id))
    .exec(db)
    .await?;
    Ok(answer_of("ok", true))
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
    let transaction = db.begin().await?;
    // Held until the end: nobody subscribes to the offer meanwhile.
    let found = search!(offer::Entity => Id eq offer_id.as_str(), GuildId eq data_id)
        .into_select()
        .select_only()
        .column(offer::Column::Id)
        .lock_exclusive()
        .into_tuple::<String>()
        .one(&transaction)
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
        .exec(&transaction)
        .await?
        .rows_affected;
    if ending > 0 {
        offer::ActiveModel {
            id: Set(offer_id),
            enabled: Set(false),
            ..Default::default()
        }
        .update(&transaction)
        .await?;
        transaction.commit().await?;
        return Ok(Json(json!({ "ok": true, "result": "disabled" })).into_response());
    }
    offer::Entity::delete_by_id(offer_id)
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(Json(removed).into_response())
}
