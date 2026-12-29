//! `POST /forum/categories/reorder`: `ids`, the categories of the forum in their order.
use runique::{
    prelude::{serde_json::json, *},
    sea_orm::TransactionTrait,
};

use crate::{SiteMember, forbidden, sent_fields::texts};
use base_database::{data_server::data_server, db::now};
use base_web::{request::JsonBody, response::Failure};
use entities_websites::site_forum_category::{ActiveModel, Column, Entity};

const MOST_CATEGORIES: usize = 30;

pub async fn reorder(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    if !member.manage {
        return Err(forbidden());
    }
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let ids = texts(&sent["ids"], MOST_CATEGORIES).unwrap_or_default();
    let transaction = db.begin().await?;
    for (place, id) in (0..).zip(ids) {
        Entity::update_many()
            .set(ActiveModel {
                sort_order: Set(place),
                updated_at: Set(now()),
                ..Default::default()
            })
            .filter(Column::Id.eq(id))
            .filter(Column::GuildId.eq(data_id.as_str()))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
