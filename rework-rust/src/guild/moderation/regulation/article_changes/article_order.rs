//! The order of the articles.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use sea_orm::{DatabaseTransaction, TransactionTrait};

use super::{bad_request, enter, record_write};
use base_database::places::numbered;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::strings_in,
    sent_values::{number, whole_in},
};
use entities_servers::{
    guild,
    guild_regulation_article::{Column, Entity},
};
use guild_core::access::Own;

/// The rank sent for an article; `None` for what isn't a number.
pub(super) fn sent_rank(body: &Value) -> Result<Option<i32>, Failure> {
    let Some(rank) = number(body.get("sortOrder")) else {
        return Ok(None);
    };
    whole_in(&Value::from(rank), &(i32::MIN..=i32::MAX))
        .map(Some)
        .ok_or_else(|| bad_request("api.payload_invalid"))
}

/// Holds the server until the transaction ends: two changes at once would give
/// the same rank twice.
pub(super) async fn hold_order(
    transaction: &DatabaseTransaction,
    data_id: &str,
) -> Result<(), DbErr> {
    guild::Entity::find_by_id(data_id)
        .select_only()
        .column(guild::Column::Id)
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple::<String>()
        .one(transaction)
        .await?;
    Ok(())
}

/// Numbers the articles from 0: those of `first` in that order, then the others
/// in the order they had. Unknown identifiers and repeated ones are left out.
/// Gives how many articles there are.
pub(super) async fn renumber(
    transaction: &DatabaseTransaction,
    data_id: &str,
    first: &[&str],
) -> Result<usize, DbErr> {
    let known: Vec<String> = Entity::find()
        .select_only()
        .column(Column::Id)
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::CreatedAt)
        .into_tuple()
        .all(transaction)
        .await?;
    let mut left: HashSet<&str> = known.iter().map(String::as_str).collect();
    let mut ordered: Vec<&str> = first.iter().copied().filter(|id| left.remove(id)).collect();
    ordered.extend(
        known
            .iter()
            .map(String::as_str)
            .filter(|id| left.contains(id)),
    );

    let ranks: Vec<(&str, i32)> = ordered.into_iter().zip(0..).collect();
    numbered::<Entity>(
        Column::Id,
        Column::SortOrder,
        Some(Column::UpdatedAt),
        &ranks,
    )
    .exec(transaction)
    .await?;
    Ok(ranks.len())
}

/// `PATCH /regulation/articles/reorder`: `{ articleIds }`, the articles to put
/// first, in their new order.
pub async fn reorder(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, |rights| rights.can_configure).await?;
    let first: Vec<&str> = body
        .get("articleIds")
        .into_iter()
        .flat_map(strings_in)
        .filter(|id| !id.is_empty())
        .collect();
    if first.is_empty() {
        return Err(bad_request("api.regulation_order_invalid"));
    }

    let transaction = db.begin().await?;
    hold_order(&transaction, &data_id).await?;
    let count = renumber(&transaction, &data_id, &first).await?;
    transaction.commit().await?;

    let details = format!("{count} article(s) réorganisé(s).");
    let action = "Réordonnancement articles règlement";
    record_write(&engine, &member, action, &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
