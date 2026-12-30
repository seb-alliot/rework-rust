//! `/marketplace/settings`: what the members may sell, and on what terms.
use runique::prelude::*;
use runique::sea_orm::ActiveValue::Unchanged;

use super::{JOURNAL, MODULE, TradedItem, check_right, enter, refused, traded_items};
use crate::{
    answer_of,
    formulaires::{MarketRules, SentRules, market_rules as rules},
    game_settings::settings::of_server,
    rewards::reward_checks::items_of,
};
use base_discord::server_content::channels;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use entities_games::{
    economy_config::{ActiveModel, Entity, Model},
    rpg_item,
};
use guild_core::{
    access::{InGuild, Own},
    journal,
    network::data_server_of,
};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;

/// The settings as the market follows them: one out of its limits is brought back within.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketSettings {
    pub marketplace_tax_percent: i32,
    pub market_max_duration_hours: i32,
    /// At once, for a member; 0 for no limit.
    pub market_max_listings: i32,
    pub market_min_unit_price: i32,
    pub market_max_unit_price: i32,
    pub market_bid_step_percent: i32,
    pub market_anti_snipe_min: i32,
    /// From which price a sale is announced; 0 for none.
    pub market_big_sale_price: i32,
    pub market_lock_bid_auctions: bool,
    pub market_dm_enabled: bool,
    pub market_announce_listings: bool,
    pub market_blocked_item_ids: Vec<String>,
    pub market_announce_channel_id: Option<String>,
}

impl From<Model> for MarketSettings {
    fn from(row: Model) -> Self {
        let within = |value: i32, (least, most): rules::Limits| Ord::clamp(value, least, most);
        Self {
            marketplace_tax_percent: within(row.marketplace_tax_percent, rules::TAX),
            market_max_duration_hours: within(row.market_max_duration_hours, rules::HOURS),
            market_max_listings: within(row.market_max_listings, rules::LISTINGS),
            market_min_unit_price: within(row.market_min_unit_price, rules::PRICE),
            market_max_unit_price: within(row.market_max_unit_price, rules::PRICE),
            market_bid_step_percent: within(row.market_bid_step_percent, rules::BID_STEP),
            market_anti_snipe_min: within(row.market_anti_snipe_min, rules::EXTENSION),
            market_big_sale_price: within(row.market_big_sale_price, rules::BIG_SALE),
            market_lock_bid_auctions: row.market_lock_bid_auctions,
            market_dm_enabled: row.market_dm_enabled,
            market_announce_listings: row.market_announce_listings,
            market_blocked_item_ids: row.market_blocked_item_ids.unwrap_or_default(),
            market_announce_channel_id: row.market_announce_channel_id,
        }
    }
}

#[derive(Serialize)]
struct SettingsAnswer {
    config: MarketSettings,
    /// Those the server may keep out of the market.
    items: Vec<TradedItem>,
}

/// `GET /marketplace/settings`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let items = rpg_item::Entity::find()
        .filter(items_of(&data_id))
        .order_by_asc(rpg_item::Column::Name);
    let (row, items) = tokio::try_join!(of_server(db, &data_id), traded_items(items, db))?;
    Ok(Json(SettingsAnswer {
        config: row.into(),
        items,
    })
    .into_response())
}

/// `PATCH /marketplace/settings`: a field left out stays as it is.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let sections = enter(db, &member).await?;
    check_right(&member, sections.rights(MODULE).can_configure)?;
    let Some(SentRules { mut row, names }) = MarketRules::read(&body) else {
        return Err(refused(WRONG, "arc_bad_settings", "mar_bad_settings"));
    };
    if let Set(Some(channel_id)) = &row.market_announce_channel_id
        && !channels::is_of_server(channel_id, guild_id).await?
    {
        return Err(refused(
            WRONG,
            "bday_channel_missing",
            "mar_channel_missing",
        ));
    }

    let data_id = data_server_of(db, guild_id, Entity).await;
    let current = MarketSettings::from(of_server(db, &data_id).await?);
    let least = row.market_min_unit_price.try_as_ref();
    let most = row.market_max_unit_price.try_as_ref();
    if least.unwrap_or(&current.market_min_unit_price)
        > most.unwrap_or(&current.market_max_unit_price)
    {
        return Err(refused(WRONG, "mar_price_range", "mar_price_range"));
    }
    row.guild_id = Unchanged(data_id);
    let saved: MarketSettings = ActiveModel::update(row, db).await?.into();

    let details = format!("Réglages modifiés : {}.", names.join(", "));
    let action = "Mise à jour configuration Marché";
    journal::note_by_hand(db, &member, JOURNAL, action, &details).await;
    forget_server_at_once(&engine, guild_id).await;
    Ok(answer_of("config", saved))
}
