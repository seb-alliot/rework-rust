//! `GET /marketplace`: what members sell to each other, and their last sales.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use crate::ECONOMY;
use base::{
    common::{
        database::{db::now, whole_row::whole_row},
        web::response::Failure,
    },
    discord::people::identities,
};
use entities_games::rpg_item;
use entities_settings::{
    marketplace_listing as listing, marketplace_listing::ListingStatus,
    marketplace_transaction as sale,
};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};

/// The module, and its section.
const MARKETPLACE: &str = "marketplace";

const LISTINGS_SHOWN: u64 = 50;
const SALES_SHOWN: u64 = 30;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

/// The marketplace is a page of the economy: closing that section closes it
/// too, with a refusal of its own.
async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let sections = Sections::of(db, member, MARKETPLACE).await?;
    if member.access.can_manage_settings() {
        return Ok(());
    }
    if !sections.rights(MARKETPLACE).can_view {
        return Err(sections::closed(MARKETPLACE));
    }
    if !sections.rights(ECONOMY).can_view {
        let why = t("api.marketplace_closed");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    Ok(())
}

/// `lines` with the item each one is about, `null` for one deleted since.
fn with_items(lines: Vec<Value>, items: &HashMap<String, Value>) -> Vec<Value> {
    lines
        .into_iter()
        .map(|mut line| {
            let item = line["itemId"].as_str().and_then(|id| items.get(id));
            line["item"] = json!(item);
            line
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketplaceAnswer {
    pub active_listings: Vec<Value>,
    pub recent_transactions: Vec<Value>,
    pub total_transactions: i64,
    pub total_volume: i64,
    pub members: Map<String, Value>,
}

/// `GET /marketplace`, the latest listings and sales first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let listings = listing::Entity::find()
        .filter(listing::Column::GuildId.eq(data_id.as_str()))
        .filter(listing::Column::Status.eq(ListingStatus::Active))
        .filter(listing::Column::ExpiresAt.gt(now()))
        .order_by_desc(listing::Column::CreatedAt)
        .limit(LISTINGS_SHOWN)
        .all(db);
    let of_server = || sale::Entity::find().filter(sale::Column::GuildId.eq(data_id.as_str()));
    let sales = of_server()
        .order_by_desc(sale::Column::CreatedAt)
        .limit(SALES_SHOWN)
        .all(db);
    let totals = of_server()
        .select_only()
        .column_as(sale::Column::Id.count(), "sales")
        .column_as(sale::Column::Price.sum(), "volume")
        .into_tuple::<(i64, Option<i64>)>()
        .one(db);
    let (listings, sales, totals) = tokio::try_join!(listings, sales, totals)?;
    let (sold, volume) = totals.unwrap_or_default();

    let item_ids: HashSet<&str> = listings
        .iter()
        .map(|listing| listing.item_id.as_str())
        .chain(sales.iter().map(|sale| sale.item_id.as_str()))
        .collect();
    let items: HashMap<String, _> = rpg_item::Entity::find()
        .select_only()
        .columns([
            rpg_item::Column::Id,
            rpg_item::Column::Name,
            rpg_item::Column::Emoji,
        ])
        .filter(rpg_item::Column::Id.is_in(item_ids))
        .into_tuple::<(String, String, String)>()
        .all(db)
        .await?
        .into_iter()
        .map(|(id, name, emoji)| {
            let item = json!({ "id": id, "name": name, "emoji": emoji });
            (id, item)
        })
        .collect();

    let of_listings = listings
        .iter()
        .flat_map(|listing| [Some(&listing.seller_id), listing.bidder_id.as_ref()]);
    let of_sales = sales
        .iter()
        .flat_map(|sale| [Some(&sale.seller_id), Some(&sale.buyer_id)]);
    let user_ids: HashSet<&str> = of_listings
        .chain(of_sales)
        .flatten()
        .map(String::as_str)
        .filter(|user_id| !user_id.is_empty())
        .collect();
    let user_ids: Vec<&str> = user_ids.into_iter().collect();
    // Without the names, the page shows the identifiers.
    let known = identities::of_members(db, &member.guild_id, &user_ids, PICTURE).await;
    let members: Map<String, Value> = known
        .unwrap_or_default()
        .into_iter()
        .map(|(user_id, who)| {
            let shown = json!({ "displayName": who.name, "avatarUrl": who.avatar_url });
            (user_id, shown)
        })
        .collect();

    let listings = listings.iter().map(whole_row).collect();
    let sales = sales.iter().map(whole_row).collect();
    Ok(Json(MarketplaceAnswer {
        active_listings: with_items(listings, &items),
        recent_transactions: with_items(sales, &items),
        total_transactions: sold,
        total_volume: volume.unwrap_or(0),
        members,
    })
    .into_response())
}
