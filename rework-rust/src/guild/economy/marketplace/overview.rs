//! `GET /marketplace`: how much is on sale, and what was sold since the first day.
use runique::prelude::*;

use super::{enter, listings::on_sale};
use base_web::response::Failure;
use entities_settings::marketplace_transaction::{Column, Entity};
use guild_core::{access::InGuild, network::data_server_of};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketAnswer {
    pub active_listings: u64,
    pub total_transactions: i64,
    pub total_volume: i64,
    pub total_tax: i64,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let totals = search!(Entity => GuildId eq data_id.as_str())
        .into_select()
        .select_only()
        .column_as(Column::Id.count(), "sales")
        .column_as(Column::Price.sum(), "volume")
        .column_as(Column::Tax.sum(), "tax")
        .into_tuple::<(i64, Option<i64>, Option<i64>)>()
        .one(db);
    let listed = on_sale(&data_id);
    let (active_listings, totals) = tokio::try_join!(listed.count(db), totals)?;
    let (sales, volume, tax) = totals.unwrap_or_default();
    Ok(Json(MarketAnswer {
        active_listings,
        total_transactions: sales,
        total_volume: volume.unwrap_or(0),
        total_tax: tax.unwrap_or(0),
    })
    .into_response())
}
