//! `POST /lotteries/{lottery_id}/cancel`: an open lottery is called off, and what was
//! paid on Discord given back.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::{DatabaseTransaction, TransactionTrait},
};

use super::{
    LotteryInPath, announcement, conflict,
    drafts::{find_lottery, record_write},
    requests,
    stored::{self, Terms},
};
use base_database::db::now;
use base_web::response::Failure;
use entities_games::{
    lottery::{ActiveModel, Column, Entity, Model},
    lottery_purchase as purchase,
};
use guild_core::{access::Own, provisioning::to_the_end};
use guild_progression::{belongings, coins};

/// The purchases one statement marks: a statement only takes so many values.
const MARKED_AT_ONCE: usize = 10_000;

#[derive(Clone, Copy, Serialize)]
struct Refunds {
    refunded: usize,
    /// Paid outside Discord, or with an item removed since: the staff sees to them.
    failed: usize,
}

/// A purchase: its identifier, who made it and the offer they took.
type Bought = (String, String, Value);

/// What the purchases give back.
#[derive(Default)]
struct GivenBack<'a> {
    purchases: Vec<&'a str>,
    coins: Vec<(&'a str, i64)>,
    items: HashMap<(&'a str, &'a str), i64>,
}

impl<'a> GivenBack<'a> {
    /// `known`: the items that still exist.
    fn of(bought: &'a [Bought], known: &HashSet<String>) -> Self {
        let mut back = Self::default();
        for (id, user_id, offer) in bought {
            match stored::offer(offer).map(|offer| offer.terms) {
                Some(Terms::Coins { coins, .. }) => back.coins.push((user_id, coins)),
                Some(Terms::Item {
                    item_id, quantity, ..
                }) if known.contains(item_id) => {
                    *back.items.entry((user_id, item_id)).or_default() += quantity;
                }
                // Nothing was paid.
                Some(Terms::Free { .. }) => {}
                _ => continue,
            }
            back.purchases.push(id);
        }
        back
    }
}

/// Gives back what was paid, in the transaction that calls the lottery off.
async fn refund(transaction: &DatabaseTransaction, lottery: &Model) -> Result<Refunds, DbErr> {
    let data_id = lottery.guild_id.as_str();
    let bought: Vec<Bought> = purchase::Entity::find()
        .select_only()
        .columns([
            purchase::Column::Id,
            purchase::Column::UserId,
            purchase::Column::Offer,
        ])
        .filter(purchase::Column::LotteryId.eq(lottery.id.as_str()))
        .filter(purchase::Column::RefundedAt.is_null())
        .filter(purchase::Column::Status.eq("PAID"))
        .into_tuple()
        .all(transaction)
        .await?;
    let paid_with = bought.iter().filter_map(|(_, _, offer)| {
        match stored::offer(offer).map(|offer| offer.terms) {
            Some(Terms::Item { item_id, .. }) => Some(item_id),
            _ => None,
        }
    });
    let paid_with: HashSet<&str> = paid_with.collect();
    let known = if paid_with.is_empty() {
        HashSet::new()
    } else {
        let paid_with: Vec<&str> = paid_with.into_iter().collect();
        belongings::known_items(transaction, data_id, &paid_with).await?
    };

    let back = GivenBack::of(&bought, &known);
    for purchases in back.purchases.chunks(MARKED_AT_ONCE) {
        purchase::Entity::update_many()
            .set(purchase::ActiveModel {
                refunded_at: Set(Some(now())),
                ..Default::default()
            })
            .filter(purchase::Column::Id.is_in(purchases.iter().copied()))
            .exec(transaction)
            .await?;
    }
    coins::give_several_in(transaction, data_id, &back.coins).await?;
    let items: HashMap<(&str, &str), i32> = back
        .items
        .into_iter()
        .map(|(line, quantity)| (line, i32::try_from(quantity).unwrap_or(i32::MAX)))
        .collect();
    belongings::add_items(transaction, data_id, &items).await?;
    let refunded = back.purchases.len();
    Ok(Refunds {
        refunded,
        failed: bought.len() - refunded,
    })
}

/// Calls the lottery off and gives back what was paid, all or nothing: when it fails the
/// lottery stays open, and can be called off again.
async fn call_off(engine: &AEngine, lottery: &Model) -> Result<Refunds, Failure> {
    let transaction = engine.db.begin().await?;
    let cancelled = Entity::update_many()
        .set(ActiveModel {
            status: Set("CANCELLED".to_string()),
            cancelled_at: Set(Some(now())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(lottery.id.as_str()))
        .filter(Column::Status.eq("OPEN"))
        .exec(&transaction)
        .await?;
    if cancelled.rows_affected == 0 {
        return Err(conflict("lot_not_open"));
    }
    requests::close_pending(&transaction, &lottery.id).await?;
    let refunds = refund(&transaction, lottery).await?;
    transaction.commit().await?;
    Ok(refunds)
}

pub async fn cancel(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LotteryInPath { lottery_id }): Path<LotteryInPath>,
) -> Result<Response, Failure> {
    let (_, lottery) = find_lottery(&engine.db, &member, &lottery_id).await?;
    let refunds = to_the_end(async move {
        let refunds = call_off(&engine, &lottery).await?;
        announcement::follow_aside(&engine.db, &lottery.id);
        requests::expire_notices_aside(&engine.db, &lottery);
        let Refunds { refunded, failed } = refunds;
        let details = format!(
            "« {} » : {refunded} achats remboursés, {failed} en échec",
            lottery.title
        );
        record_write(&engine, &member, "Annulation d'une loterie", &details).await;
        Ok(refunds)
    })
    .await?;
    Ok(Json(json!(refunds)).into_response())
}
