//! `GET /lotteries/{lottery_id}/stats`: what the tickets of a lottery sold:
//! by hour, by offer, to whom, and for what.
use runique::prelude::Serialize;
use std::{cmp::Reverse, collections::BTreeMap};

use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{
    LOTTERY, LotteryInPath, PICTURE, admins_only, refused_with as refused, stored, with_identity,
};
use base::{
    common::{web::response::Failure, writing::format::iso_date},
    discord::people::present_members::known_members,
};
use entities_games::{lottery, lottery_purchase as purchase};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

const HOUR: i64 = 3600;
const MOST_BUYERS: usize = 5;

/// What was sold of one thing.
#[derive(Clone, Copy, Default)]
struct Sold {
    tickets: i64,
    purchases: i64,
}

impl Sold {
    fn add(&mut self, tickets: i64) {
        self.tickets += tickets;
        self.purchases += 1;
    }
}

/// The sum kept for `key`, in the order the keys were first met.
fn sum_of<K: PartialEq, T: Default>(sums: &mut Vec<(K, T)>, key: K) -> &mut T {
    let at = sums.iter().position(|(known, _)| *known == key);
    let at = at.unwrap_or_else(|| {
        sums.push((key, T::default()));
        sums.len() - 1
    });
    &mut sums[at].1
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesAnswer<'a> {
    pub tickets: i64,
    pub purchases: usize,
    pub participants: usize,
    pub timeline: Vec<SalesOfHour>,
    pub offers: Vec<ListedOffer>,
    pub top_buyers: Vec<Value>,
    pub revenue: SalesRevenue<'a>,
}

#[derive(Serialize)]
pub struct SalesRevenue<'a> {
    pub coins: i64,
    pub items: Vec<ListedSaleItem<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedSaleItem<'a> {
    pub item_id: &'a str,
    pub quantity: i64,
}

#[derive(Serialize)]
pub struct ListedOffer {
    pub offer: Value,
    pub tickets: i64,
    pub purchases: i64,
}

#[derive(Serialize)]
pub struct SalesOfHour {
    pub hour: String,
    pub tickets: i64,
    pub purchases: i64,
}

/// `GET /lotteries/{lottery_id}/stats`, from the purchases paid. For
/// administrators.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(LotteryInPath { lottery_id }): Path<LotteryInPath>,
) -> Result<Response, Failure> {
    type Row = (String, i32, Value, NaiveDateTime);
    let db = &engine.db;
    Sections::of(db, &member, LOTTERY).await?;
    if !member.access.can_manage_settings() {
        return Err(admins_only());
    }
    let guild_id = member.guild_id.as_str();
    let known = lottery::Entity::find()
        .filter(lottery::Column::Id.eq(lottery_id.as_str()))
        .filter(lottery::Column::GuildId.eq(data_server(db, guild_id).await))
        .count(db)
        .await?;
    if known == 0 {
        let why = "Loterie introuvable.";
        return Err(refused(StatusCode::NOT_FOUND, "lot_not_found", why));
    }
    // In the order they were made: the first buyer and the first offer win a tie.
    let sales: Vec<Row> = purchase::Entity::find()
        .select_only()
        .columns([
            purchase::Column::UserId,
            purchase::Column::Tickets,
            purchase::Column::Offer,
            purchase::Column::CreatedAt,
        ])
        .filter(purchase::Column::LotteryId.eq(lottery_id.as_str()))
        .filter(purchase::Column::Status.eq("PAID"))
        .order_by_asc(purchase::Column::CreatedAt)
        .order_by_asc(purchase::Column::Id)
        .into_tuple()
        .all(db)
        .await?;

    let mut tickets = 0;
    let mut coins = 0;
    let mut hours: BTreeMap<i64, Sold> = BTreeMap::new();
    let mut offers: Vec<(Value, (Value, Sold))> = Vec::new();
    let mut rank_of_buyer: HashMap<&str, usize> = HashMap::new();
    let mut buyers: Vec<(&str, i64)> = Vec::new();
    let mut items: Vec<(String, i64)> = Vec::new();
    for (user_id, sold, stored, at) in &sales {
        let sold = i64::from(*sold);
        tickets += sold;
        let rank = *rank_of_buyer.entry(user_id.as_str()).or_insert_with(|| {
            buyers.push((user_id.as_str(), 0));
            buyers.len() - 1
        });
        buyers[rank].1 += sold;
        let hour = at.and_utc().timestamp().div_euclid(HOUR) * HOUR;
        hours.entry(hour).or_default().add(sold);

        // What no longer reads as an offer still counts above.
        let (Some(terms), Some(offer)) = (stored::offer_terms(stored), stored::offer(stored))
        else {
            continue;
        };
        let number = |key: &str| terms[key].as_f64().unwrap_or_default() as i64;
        match terms["kind"].as_str() {
            Some("COINS") => coins += number("coins"),
            Some("ITEM") => {
                let item = terms["itemId"].as_str().unwrap_or_default().to_string();
                *sum_of(&mut items, item) += number("quantity");
            }
            _ => {}
        }
        // The same offer under another button is the same offer: the look kept
        // is the first one.
        let (shown, total) = sum_of(&mut offers, terms);
        if shown.is_null() {
            *shown = offer;
        }
        total.add(sold);
    }
    // Both sorts leave what is equal in the order of the sales.
    offers.sort_by_key(|(_, (_, sold))| Reverse(sold.tickets));
    let participants = buyers.len();
    buyers.sort_by_key(|(_, held)| Reverse(*held));
    buyers.truncate(MOST_BUYERS);

    let user_ids: Vec<&str> = buyers.iter().map(|(user_id, _)| *user_id).collect();
    let known = known_members(db, guild_id, &user_ids, PICTURE).await?;
    let timeline: Vec<_> = hours
        .iter()
        .filter_map(|(hour, sold)| {
            let hour = DateTime::from_timestamp(*hour, 0)?.naive_utc();
            Some(SalesOfHour {
                hour: iso_date(&hour),
                tickets: sold.tickets,
                purchases: sold.purchases,
            })
        })
        .collect();
    let offers: Vec<_> = offers
        .into_iter()
        .map(|(_, (offer, sold))| ListedOffer {
            offer,
            tickets: sold.tickets,
            purchases: sold.purchases,
        })
        .collect();
    let top_buyers: Vec<Value> = buyers
        .iter()
        .map(|(user_id, held)| with_identity(json!({ "tickets": held }), user_id, &known))
        .collect();
    let items: Vec<_> = items
        .iter()
        .map(|(item, quantity)| ListedSaleItem {
            item_id: item,
            quantity: *quantity,
        })
        .collect();
    Ok(Json(SalesAnswer {
        tickets,
        purchases: sales.len(),
        participants,
        timeline,
        offers,
        top_buyers,
        revenue: SalesRevenue { coins, items },
    })
    .into_response())
}
