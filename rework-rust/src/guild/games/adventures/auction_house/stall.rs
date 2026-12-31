//! What is on sale, as the screens of `/market` show it.
use runique::{prelude::*, sea_orm::QueryTrait};

use entities_games::rpg_item::{Column as ItemColumn, Entity as Items, Model as Item};
use entities_settings::{
    marketplace_listing::{Column, ListingType, Model},
    marketplace_transaction as sale,
};
use guild_economy::marketplace::listings::on_sale;

/// Which listings.
#[derive(Default)]
pub struct Asked<'a> {
    pub kind: Option<ListingType>,
    /// `WEAPON`, `ARMOR`…
    pub item_kind: Option<&'a str>,
    pub seller_id: Option<&'a str>,
}

/// A page of them, the last ones first. No item for one deleted since.
pub struct Stall {
    pub listings: Vec<(Model, Option<Item>)>,
    pub total: u64,
    /// The first being zero; the last one when the list got shorter meanwhile.
    pub page: u64,
    /// At least one.
    pub page_count: u64,
}

impl Asked<'_> {
    pub async fn page(
        &self,
        db: &ADb,
        data_id: &str,
        page: u64,
        size: u64,
    ) -> Result<Stall, DbErr> {
        let mut listed = on_sale(data_id);
        if let Some(kind) = &self.kind {
            listed = listed.filter(Column::Kind.eq(kind.clone()));
        }
        if let Some(seller_id) = self.seller_id {
            listed = listed.filter(Column::SellerId.eq(seller_id));
        }
        if let Some(kind) = self.item_kind {
            let of_kind = Items::find()
                .select_only()
                .column(ItemColumn::Id)
                .filter(ItemColumn::Kind.eq(kind))
                .into_query();
            listed = listed.filter(Column::ItemId.in_subquery(of_kind));
        }
        let total = listed.clone().count(db).await?;
        let page_count = Ord::max(1, total.div_ceil(size));
        let page = Ord::min(page, page_count - 1);
        let rows = listed
            .order_by_desc(Column::CreatedAt)
            .order_by_asc(Column::Id)
            .offset(page * size)
            .limit(size)
            .all(db)
            .await?;
        Ok(Stall {
            listings: with_items(db, rows, |row| &row.item_id).await?,
            total,
            page,
            page_count,
        })
    }
}

/// An open listing and its item; `None` once it is over.
pub async fn open_listing(
    db: &ADb,
    data_id: &str,
    listing_id: &str,
) -> Result<Option<(Model, Item)>, DbErr> {
    let listing = on_sale(data_id)
        .filter(Column::Id.eq(listing_id))
        .one(db)
        .await?;
    let Some(listing) = listing else {
        return Ok(None);
    };
    let item = Items::find_by_id(listing.item_id.as_str()).one(db).await?;
    Ok(item.map(|item| (listing, item)))
}

/// The last sales a player made.
pub async fn last_sales(
    db: &ADb,
    data_id: &str,
    seller_id: &str,
    most: u64,
) -> Result<Vec<(sale::Model, Option<Item>)>, DbErr> {
    let sales = search!(sale::Entity =>
        GuildId eq data_id, SellerId eq seller_id, desc CreatedAt)
    .limit(most)
    .all(db)
    .await?;
    with_items(db, sales, |sale| &sale.item_id).await
}

async fn with_items<T>(
    db: &ADb,
    rows: Vec<T>,
    item_id: impl Fn(&T) -> &String,
) -> Result<Vec<(T, Option<Item>)>, DbErr> {
    let item_ids: HashSet<&str> = rows.iter().map(|row| item_id(row).as_str()).collect();
    if item_ids.is_empty() {
        return Ok(Vec::new());
    }
    let items = search!(Items => Id in (item_ids)).all(db).await?;
    let items: HashMap<String, Item> = items
        .into_iter()
        .map(|item| (item.id.clone(), item))
        .collect();
    let rows = rows.into_iter().map(|row| {
        let item = items.get(item_id(&row)).cloned();
        (row, item)
    });
    Ok(rows.collect())
}
