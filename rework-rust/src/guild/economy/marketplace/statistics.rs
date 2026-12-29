//! `GET /marketplace/stats?days=`: the sales of the last 7 or 30 days, and those to check.
use runique::{
    chrono::{NaiveDate, NaiveTime},
    prelude::*,
    utils::aliases::ADb,
};

use super::{
    SoldItem, Trader, enter,
    figures::{self, Day, Sale, TopItem, TopSeller},
    items_of_lines,
    suspicious_sales::{self, FarPrice, OftenTogether},
    traders,
};
use base_web::response::Failure;
use entities_settings::marketplace_transaction::{Column, Entity};
use guild_core::{access::InGuild, network::data_server};

const PERIODS: [u64; 2] = [7, 30];
/// The sales read of a period: past them, the figures are about the last ones.
const MOST_SALES: u64 = 10_000;

#[derive(Deserialize)]
pub struct Period {
    days: Option<String>,
}

/// A line and its item.
#[derive(Serialize)]
pub struct WithItem<'a, T> {
    #[serde(flatten)]
    pub line: T,
    #[serde(flatten)]
    pub sold: SoldItem<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatisticsAnswer<'a> {
    pub days: u64,
    pub truncated: bool,
    pub sales: usize,
    pub volume: i64,
    pub tax: i64,
    pub daily: Vec<Day>,
    pub top_items: Vec<WithItem<'a, TopItem>>,
    pub top_sellers: Vec<TopSeller>,
    pub suspicious_prices: Vec<WithItem<'a, FarPrice>>,
    pub suspicious_pairs: Vec<OftenTogether>,
    pub members: HashMap<String, Trader>,
}

/// The sales from the day `first` on, before the day `end` if any, the last ones first.
async fn sales_since(
    db: &ADb,
    data_id: &str,
    first: NaiveDate,
    end: Option<NaiveDate>,
) -> Result<Vec<Sale>, DbErr> {
    let mut sold = search!(Entity =>
        GuildId eq data_id, CreatedAt gte first.and_time(NaiveTime::MIN), desc CreatedAt);
    if let Some(end) = end {
        sold = sold.filter(Column::CreatedAt.lt(end.and_time(NaiveTime::MIN)));
    }
    sold.limit(MOST_SALES)
        .into_select()
        .into_partial_model()
        .all(db)
        .await
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(Period { days }): Query<Period>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let days = days.and_then(|days| days.parse().ok());
    let days = days
        .filter(|days| PERIODS.contains(days))
        .unwrap_or(PERIODS[0]);

    // The days are those of UTC, as the bot cuts them.
    let today = Utc::now().date_naive();
    let first = figures::first_day(today, days);
    let before = figures::first_day(first, days + 1);
    let (sales, previous) = tokio::try_join!(
        sales_since(db, &data_id, first, None),
        sales_since(db, &data_id, before, Some(first)),
    )?;
    let top_items = figures::top_items(&sales, &previous);
    let top_sellers = figures::top_sellers(&sales);
    let far_prices = suspicious_sales::far_prices(&sales);
    let pairs = suspicious_sales::often_together(&sales);

    let of_top = top_items.iter().map(|top| top.item_id.clone());
    let of_far = far_prices.iter().map(|far| far.item_id.clone());
    let item_ids: HashSet<String> = of_top.chain(of_far).collect();
    let user_ids = top_sellers
        .iter()
        .map(|seller| seller.user_id.as_str())
        .chain(
            far_prices
                .iter()
                .flat_map(|far| [far.seller_id.as_str(), far.buyer_id.as_str()]),
        )
        .chain(
            pairs
                .iter()
                .flat_map(|pair| pair.member_ids.iter().map(String::as_str)),
        )
        .collect();
    let items = items_of_lines(db, item_ids.iter().map(String::as_str).collect());
    let (items, members) = tokio::join!(items, traders(db, &member.guild_id, user_ids));
    let items = items?;
    let sold = |item_id: &str| SoldItem {
        item: items.get(item_id),
    };

    Ok(Json(StatisticsAnswer {
        days,
        truncated: sales.len() as u64 == MOST_SALES,
        sales: sales.len(),
        volume: figures::volume(&sales),
        tax: sales
            .iter()
            .map(|sale| i64::from(sale.tax.unwrap_or(0)))
            .sum(),
        daily: figures::by_day(&sales, today, days),
        top_items: top_items
            .into_iter()
            .map(|line| WithItem {
                sold: sold(&line.item_id),
                line,
            })
            .collect(),
        top_sellers,
        suspicious_prices: far_prices
            .into_iter()
            .map(|line| WithItem {
                sold: sold(&line.item_id),
                line,
            })
            .collect(),
        suspicious_pairs: pairs,
        members,
    })
    .into_response())
}
