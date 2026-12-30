//! `GET /marketplace/listings` and `/marketplace/history`: what is on sale and what was
//! sold, a page at a time.
use runique::prelude::*;
use runique::sea_orm::Condition;

use super::{SoldItem, Trader, enter, items_of_lines, traders};
use crate::{WithRow, rewards::reward_checks::items_of};
use base_database::{db::now, whole_row::whole_row};
use base_web::response::Failure;
use entities_games::rpg_item as item;
use entities_settings::{
    marketplace_listing as listing,
    marketplace_listing::{ListingStatus, ListingType},
    marketplace_transaction as sale,
};
use guild_core::{
    access::InGuild,
    leaderboards,
    network::{data_server, data_server_of},
};

pub const PAGE_SIZE: u64 = 20;
const LAST_PAGE: u64 = 10_000;
const LONGEST_SEARCH: usize = 100;
const MOST_ITEMS_FOUND: u64 = 200;

#[derive(Deserialize)]
pub struct Asked {
    page: Option<String>,
    search: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    sort: Option<String>,
}

impl Asked {
    /// How many lines come before the page asked.
    fn skipped(&self) -> u64 {
        let page = self.page.as_deref().and_then(|page| page.parse().ok());
        Ord::min(page.unwrap_or(0), LAST_PAGE) * PAGE_SIZE
    }

    fn searched(&self) -> String {
        let search = self.search.as_deref().unwrap_or_default().trim();
        search.chars().take(LONGEST_SEARCH).collect()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinesAnswer<'a> {
    pub rows: Vec<WithRow<SoldItem<'a>>>,
    pub total: u64,
    pub page_size: u64,
    pub members: HashMap<String, Trader>,
}

/// The items and the members whose name holds what is searched: a line only has their
/// identifiers.
struct Matches {
    item_ids: Vec<String>,
    user_ids: Vec<String>,
}

impl Matches {
    /// `None` for no search.
    async fn of(
        db: &ADb,
        guild_id: &str,
        data_id: &str,
        search: &str,
    ) -> Result<Option<Self>, DbErr> {
        if search.is_empty() {
            return Ok(None);
        }
        let items = search!(item::Entity => Name icontains search)
            .filter(items_of(data_id))
            .limit(MOST_ITEMS_FOUND)
            .into_select()
            .select_only()
            .column(item::Column::Id)
            .into_tuple::<String>()
            .all(db);
        let member_data_id = data_server(db, guild_id).await;
        let members = leaderboards::searched(db, &member_data_id, search);
        let (item_ids, members) = tokio::try_join!(items, members)?;
        let user_ids = members.map(|found| found.user_ids).unwrap_or_default();
        Ok(Some(Self { item_ids, user_ids }))
    }

    /// The lines about one of these items, or with one of these members in `people`.
    fn among<C: ColumnTrait>(&self, item: C, people: [C; 2]) -> Condition {
        let user_ids = || self.user_ids.iter().map(String::as_str);
        let about = Condition::any().add(item.is_in(self.item_ids.iter().map(String::as_str)));
        people
            .into_iter()
            .fold(about, |any, column| any.add(column.is_in(user_ids())))
    }
}

/// The listings a member can still buy.
pub(super) fn on_sale(data_id: &str) -> Select<listing::Entity> {
    search!(listing::Entity =>
        GuildId eq data_id,
        Status eq ListingStatus::Active,
        ExpiresAt gt now())
    .into_select()
}

/// `GET /marketplace/listings?page=&search=&type=&sort=`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, listing::Entity).await;

    let mut listed = on_sale(&data_id);
    if let Some(found) = Matches::of(db, &member.guild_id, &data_id, &asked.searched()).await? {
        let people = [listing::Column::SellerId, listing::Column::BidderId];
        listed = listed.filter(found.among(listing::Column::ItemId, people));
    }
    listed = match asked.kind.as_deref() {
        Some("AUCTION") => listed.filter(listing::Column::Kind.eq(ListingType::Auction)),
        Some("FIXED_PRICE") => listed.filter(listing::Column::Kind.eq(ListingType::FixedPrice)),
        _ => listed,
    };
    let total = listed.clone().count(db);
    let ordered = match asked.sort.as_deref() {
        Some("ending") => listed.order_by_asc(listing::Column::ExpiresAt),
        Some("price_asc") => listed.order_by_asc(listing::Column::Price),
        Some("price_desc") => listed.order_by_desc(listing::Column::Price),
        _ => listed.order_by_desc(listing::Column::CreatedAt),
    };
    let rows = ordered
        .order_by_asc(listing::Column::Id)
        .offset(asked.skipped())
        .limit(PAGE_SIZE)
        .all(db);
    let (rows, total) = tokio::try_join!(rows, total)?;

    let item_ids = rows.iter().map(|row| row.item_id.as_str()).collect();
    let user_ids = rows
        .iter()
        .flat_map(|row| [Some(row.seller_id.as_str()), row.bidder_id.as_deref()])
        .flatten()
        .collect();
    let items = items_of_lines(db, item_ids);
    let (items, members) = tokio::join!(items, traders(db, &member.guild_id, user_ids));
    let items = items?;
    let rows = rows.iter().map(|row| WithRow {
        row: whole_row(row),
        more: SoldItem {
            item: items.get(&row.item_id),
        },
    });
    Ok(answer(rows.collect(), total, members))
}

/// `GET /marketplace/history?page=&search=`, the last sales first.
pub async fn read_history(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, sale::Entity).await;

    let mut sold = search!(sale::Entity => GuildId eq data_id.as_str()).into_select();
    if let Some(found) = Matches::of(db, &member.guild_id, &data_id, &asked.searched()).await? {
        let people = [sale::Column::SellerId, sale::Column::BuyerId];
        sold = sold.filter(found.among(sale::Column::ItemId, people));
    }
    let total = sold.clone().count(db);
    let rows = sold
        .order_by_desc(sale::Column::CreatedAt)
        .order_by_asc(sale::Column::Id)
        .offset(asked.skipped())
        .limit(PAGE_SIZE)
        .all(db);
    let (rows, total) = tokio::try_join!(rows, total)?;

    let item_ids = rows.iter().map(|row| row.item_id.as_str()).collect();
    let user_ids = rows
        .iter()
        .flat_map(|row| [row.seller_id.as_str(), row.buyer_id.as_str()])
        .collect();
    let items = items_of_lines(db, item_ids);
    let (items, members) = tokio::join!(items, traders(db, &member.guild_id, user_ids));
    let items = items?;
    let rows = rows.iter().map(|row| WithRow {
        row: whole_row(row),
        more: SoldItem {
            item: items.get(&row.item_id),
        },
    });
    Ok(answer(rows.collect(), total, members))
}

fn answer(
    rows: Vec<WithRow<SoldItem<'_>>>,
    total: u64,
    members: HashMap<String, Trader>,
) -> Response {
    Json(LinesAnswer {
        rows,
        total,
        page_size: PAGE_SIZE,
        members,
    })
    .into_response()
}
