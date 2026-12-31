//! What the sales of a period come to: by day, by item and by seller.
use std::hash::Hash;

use runique::{
    chrono::{Days, NaiveDate, NaiveDateTime},
    prelude::*,
    sea_orm::DerivePartialModel,
};

use entities_settings::marketplace_transaction::Entity;
use guild_rpg::chance::js_numbers::rounded;

const TOP: usize = 5;

/// A sale without what the figures don't use.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
pub(super) struct Sale {
    pub id: String,
    pub item_id: String,
    pub upgrade: i32,
    pub quantity: i32,
    pub price: i32,
    pub tax: Option<i32>,
    pub seller_id: String,
    pub buyer_id: String,
    pub created_at: NaiveDateTime,
}

impl Sale {
    /// A forged item isn't compared with the same one as new.
    pub fn copy(&self) -> (&str, i32) {
        (&self.item_id, self.upgrade)
    }

    pub fn unit_price(&self) -> f64 {
        f64::from(self.price) / f64::from(self.quantity)
    }
}

pub(super) fn volume<'a>(sales: impl IntoIterator<Item = &'a Sale>) -> i64 {
    sales.into_iter().map(|sale| i64::from(sale.price)).sum()
}

/// The sales with the same key together, in the order they are first met.
pub(super) fn grouped<'a, K: Eq + Hash>(
    sales: &'a [Sale],
    key: impl Fn(&'a Sale) -> K,
) -> Vec<Vec<&'a Sale>> {
    let mut places: HashMap<K, usize> = HashMap::new();
    let mut groups: Vec<Vec<&Sale>> = Vec::new();
    for sale in sales {
        let place = *places.entry(key(sale)).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[place].push(sale);
    }
    groups
}

/// The first of the `days` days that end with `last`.
pub(super) fn first_day(last: NaiveDate, days: u64) -> NaiveDate {
    last - Days::new(days - 1)
}

#[derive(Serialize)]
pub struct Day {
    pub date: NaiveDate,
    pub volume: i64,
    pub sales: i64,
}

/// The `days` days that end `today`, those without a sale too.
pub(super) fn by_day(sales: &[Sale], today: NaiveDate, days: u64) -> Vec<Day> {
    let start = first_day(today, days);
    let mut series: Vec<Day> = (0..days)
        .map(|after| Day {
            date: start + Days::new(after),
            volume: 0,
            sales: 0,
        })
        .collect();
    for sale in sales {
        let after = (sale.created_at.date() - start).num_days();
        let day = usize::try_from(after).ok();
        if let Some(day) = day.and_then(|day| series.get_mut(day)) {
            day.volume += i64::from(sale.price);
            day.sales += 1;
        }
    }
    series
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopItem {
    pub item_id: String,
    pub upgrade: i32,
    pub quantity: i64,
    pub volume: i64,
    pub unit_price: i64,
    /// How far the average price is from the one of the period before, in percent; `null`
    /// for an item that wasn't sold then.
    pub trend_percent: Option<i64>,
}

fn average_price(sales: &[&Sale]) -> f64 {
    volume(sales.iter().copied()) as f64 / quantity(sales) as f64
}

fn quantity(sales: &[&Sale]) -> i64 {
    sales.iter().map(|sale| i64::from(sale.quantity)).sum()
}

/// The most sold items, and how their price moved since `before`.
pub(super) fn top_items(sales: &[Sale], before: &[Sale]) -> Vec<TopItem> {
    let before: HashMap<_, f64> = grouped(before, Sale::copy)
        .iter()
        .map(|group| (group[0].copy(), average_price(group)))
        .collect();
    let mut items: Vec<TopItem> = grouped(sales, Sale::copy)
        .iter()
        .map(|group| {
            let average = average_price(group);
            let past = before.get(&group[0].copy()).filter(|past| **past > 0.0);
            TopItem {
                item_id: group[0].item_id.clone(),
                upgrade: group[0].upgrade,
                quantity: quantity(group),
                volume: volume(group.iter().copied()),
                unit_price: rounded(average) as i64,
                trend_percent: past.map(|past| rounded((average / past - 1.0) * 100.0) as i64),
            }
        })
        .collect();
    items.sort_by_key(|item| std::cmp::Reverse((item.quantity, item.volume)));
    items.truncate(TOP);
    items
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopSeller {
    pub user_id: String,
    pub sales: usize,
    pub volume: i64,
}

pub(super) fn top_sellers(sales: &[Sale]) -> Vec<TopSeller> {
    let mut sellers: Vec<TopSeller> = grouped(sales, |sale| sale.seller_id.as_str())
        .iter()
        .map(|group| TopSeller {
            user_id: group[0].seller_id.clone(),
            sales: group.len(),
            volume: volume(group.iter().copied()),
        })
        .collect();
    sellers.sort_by_key(|seller| std::cmp::Reverse(seller.volume));
    sellers.truncate(TOP);
    sellers
}
