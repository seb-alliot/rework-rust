//! The sales that may only pass coins from an account to another.
use std::cmp::Reverse;

use runique::prelude::*;

use super::figures::{Sale, grouped, volume};
use base_writing::format::iso_date;
use guild_rpg::chance::js_numbers::rounded;

/// How many times over or under the usual price a sale is suspicious.
const FAR: f64 = 5.0;
/// With fewer sales, the usual price of an item means nothing.
const LEAST_SALES: usize = 5;
/// The sales between the same two members, either way, before they are told of.
const LEAST_BETWEEN_TWO: usize = 5;
const MOST_SHOWN: usize = 20;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FarPrice {
    pub id: String,
    pub item_id: String,
    pub upgrade: i32,
    pub seller_id: String,
    pub buyer_id: String,
    pub created_at: String,
    pub unit_price: i64,
    pub median_price: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OftenTogether {
    pub member_ids: [String; 2],
    pub sales: usize,
    pub volume: i64,
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    if values.len() % 2 == 1 {
        values[middle]
    } else {
        f64::midpoint(values[middle - 1], values[middle])
    }
}

/// The prices very far from the usual one of the same item, the last first.
pub(super) fn far_prices(sales: &[Sale]) -> Vec<FarPrice> {
    let mut found: Vec<(&Sale, f64)> = Vec::new();
    for group in grouped(sales, Sale::copy) {
        if group.len() < LEAST_SALES {
            continue;
        }
        let usual = median(group.iter().map(|sale| sale.unit_price()).collect());
        let is_far = |sale: &&Sale| {
            let price = sale.unit_price();
            price >= usual * FAR || price * FAR <= usual
        };
        found.extend(group.into_iter().filter(is_far).map(|sale| (sale, usual)));
    }
    found.sort_by_key(|(sale, _)| Reverse(sale.created_at));
    found.truncate(MOST_SHOWN);
    let found = found.into_iter();
    found
        .map(|(sale, usual)| FarPrice {
            id: sale.id.clone(),
            item_id: sale.item_id.clone(),
            upgrade: sale.upgrade,
            seller_id: sale.seller_id.clone(),
            buyer_id: sale.buyer_id.clone(),
            created_at: iso_date(&sale.created_at),
            unit_price: rounded(sale.unit_price()) as i64,
            median_price: rounded(usual) as i64,
        })
        .collect()
}

/// The members who trade the most with each other.
pub(super) fn often_together(sales: &[Sale]) -> Vec<OftenTogether> {
    let both = |sale: &'_ Sale| {
        let mut both = [sale.seller_id.clone(), sale.buyer_id.clone()];
        both.sort();
        both
    };
    let mut pairs: Vec<OftenTogether> = grouped(sales, both)
        .into_iter()
        .filter(|group| group.len() >= LEAST_BETWEEN_TWO)
        .map(|group| OftenTogether {
            member_ids: [group[0].seller_id.clone(), group[0].buyer_id.clone()],
            sales: group.len(),
            volume: volume(group),
        })
        .collect();
    pairs.sort_by_key(|pair| Reverse(pair.sales));
    pairs.truncate(MOST_SHOWN);
    pairs
}
