//! `GET /marketplace`: what members sell to each other, and their last sales.
use runique::prelude::Serialize;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use crate::{ECONOMY, WithRow};
use base_database::{db::now, whole_row::whole_row};
use base_discord_people::identities;
use base_web::response::Failure;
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketplaceAnswer<'a> {
    pub active_listings: Vec<WithRow<SoldItem<'a>>>,
    pub recent_transactions: Vec<WithRow<SoldItem<'a>>>,
    pub total_transactions: i64,
    pub total_volume: i64,
    pub members: HashMap<String, Trader>,
}

/// The item a line is about, `null` for one deleted since.
#[derive(Serialize)]
pub struct SoldItem<'a> {
    pub item: Option<&'a TradedItem>,
}

#[derive(Serialize)]
pub struct TradedItem {
    pub id: String,
    pub name: String,
    pub emoji: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trader {
    pub display_name: String,
    pub avatar_url: Option<String>,
}

/// Who sells, bids and buys, each once.
fn traders<'a>(listings: &'a [listing::Model], sales: &'a [sale::Model]) -> Vec<&'a str> {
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
    user_ids.into_iter().collect()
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
    let items = rpg_item::Entity::find()
        .select_only()
        .columns([
            rpg_item::Column::Id,
            rpg_item::Column::Name,
            rpg_item::Column::Emoji,
        ])
        .filter(rpg_item::Column::Id.is_in(item_ids))
        .into_tuple::<(String, String, String)>()
        .all(db);
    let user_ids = traders(&listings, &sales);
    let known = identities::of_members(db, &member.guild_id, &user_ids, PICTURE);
    let (items, known) = tokio::join!(items, known);
    let items: HashMap<String, _> = items?
        .into_iter()
        .map(|(id, name, emoji)| {
            let item = TradedItem {
                id: id.clone(),
                name,
                emoji,
            };
            (id, item)
        })
        .collect();
    // Without the names, the page shows the identifiers.
    let members: HashMap<String, Trader> = known
        .unwrap_or_default()
        .into_iter()
        .map(|(user_id, who)| {
            let shown = Trader {
                display_name: who.name,
                avatar_url: who.avatar_url,
            };
            (user_id, shown)
        })
        .collect();

    let sold_item = |item_id: &str| SoldItem {
        item: items.get(item_id),
    };
    let listings = listings.iter().map(|listing| WithRow {
        row: whole_row(listing),
        more: sold_item(&listing.item_id),
    });
    let sales = sales.iter().map(|sale| WithRow {
        row: whole_row(sale),
        more: sold_item(&sale.item_id),
    });
    Ok(Json(MarketplaceAnswer {
        active_listings: listings.collect(),
        recent_transactions: sales.collect(),
        total_transactions: sold,
        total_volume: volume.unwrap_or(0),
        members,
    })
    .into_response())
}
