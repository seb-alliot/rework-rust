//! `GET /lotteries/{lottery_id}/stats`: what the tickets of a lottery sold:
//! by hour, by offer, to whom, and for what.
use runique::prelude::Serialize;
use std::{cmp::Reverse, collections::BTreeMap};

use runique::prelude::serde_json::Value;
use runique::prelude::*;

use super::{
    LOTTERY, LotteryInPath, PICTURE, WithIdentity, admins_only, refused_with as refused,
    stored::{self, Offer, Terms},
    with_identity,
};
use base_discord_people::present_members::known_members;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::{lottery, lottery_purchase as purchase};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

const HOUR: i64 = 3600;
const MOST_BUYERS: usize = 5;

/// What was sold in an hour.
#[derive(Default)]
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesAnswer<'a> {
    pub tickets: i64,
    pub purchases: usize,
    pub participants: usize,
    pub timeline: Vec<SalesOfHour>,
    pub offers: Vec<ListedOffer<'a>>,
    pub top_buyers: Vec<WithIdentity<'a, HeldTickets>>,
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
pub struct ListedOffer<'a> {
    pub offer: Offer<'a>,
    pub tickets: i64,
    pub purchases: i64,
}

#[derive(Serialize)]
pub struct HeldTickets {
    pub tickets: i64,
}

#[derive(Serialize)]
pub struct SalesOfHour {
    pub hour: String,
    pub tickets: i64,
    pub purchases: i64,
}

/// The sales of a lottery, added up.
#[derive(Default)]
struct Tally<'a> {
    tickets: i64,
    coins: i64,
    hours: BTreeMap<i64, Sold>,
    offers: Vec<ListedOffer<'a>>,
    /// Who bought, in the order of their first purchase, and how many tickets.
    buyers: Vec<(&'a str, i64)>,
    rank_of_buyer: HashMap<&'a str, usize>,
    items: Vec<ListedSaleItem<'a>>,
}

impl<'a> Tally<'a> {
    fn add(&mut self, user_id: &'a str, sold: i64, offer: &'a Value, at: &NaiveDateTime) {
        self.tickets += sold;
        let rank = *self.rank_of_buyer.entry(user_id).or_insert_with(|| {
            self.buyers.push((user_id, 0));
            self.buyers.len() - 1
        });
        self.buyers[rank].1 += sold;
        let hour = at.and_utc().timestamp().div_euclid(HOUR) * HOUR;
        self.hours.entry(hour).or_default().add(sold);
        // What no longer reads as an offer still counts above.
        if let Some(offer) = stored::offer(offer) {
            self.add_offer(offer, sold);
        }
    }

    fn add_offer(&mut self, offer: Offer<'a>, sold: i64) {
        match offer.terms {
            Terms::Coins { coins, .. } => self.coins += coins,
            Terms::Item {
                item_id, quantity, ..
            } => match self.items.iter_mut().find(|item| item.item_id == item_id) {
                Some(item) => item.quantity += quantity,
                None => self.items.push(ListedSaleItem { item_id, quantity }),
            },
            _ => {}
        }
        // The same offer under another button is the same offer: the look kept
        // is the first one.
        let mut offers = self.offers.iter_mut();
        match offers.find(|known| known.offer.terms == offer.terms) {
            Some(known) => {
                known.tickets += sold;
                known.purchases += 1;
            }
            None => self.offers.push(ListedOffer {
                offer,
                tickets: sold,
                purchases: 1,
            }),
        }
    }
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
        .count(db);
    // In the order they were made: the first buyer and the first offer win a tie.
    let sales = purchase::Entity::find()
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
        .into_tuple::<Row>()
        .all(db);
    let (known, sales) = tokio::try_join!(known, sales)?;
    if known == 0 {
        let why = "Loterie introuvable.";
        return Err(refused(StatusCode::NOT_FOUND, "lot_not_found", why));
    }

    let mut tally = Tally::default();
    for (user_id, tickets, offer, at) in &sales {
        tally.add(user_id, i64::from(*tickets), offer, at);
    }
    let Tally {
        tickets,
        coins,
        hours,
        mut offers,
        mut buyers,
        items,
        ..
    } = tally;
    // Both sorts leave what is equal in the order of the sales.
    offers.sort_by_key(|offer| Reverse(offer.tickets));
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
    let top_buyers = buyers
        .iter()
        .map(|(user_id, held)| with_identity(HeldTickets { tickets: *held }, user_id, &known))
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
