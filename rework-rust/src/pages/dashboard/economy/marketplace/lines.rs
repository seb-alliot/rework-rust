//! What is on sale, and what was sold.
use runique::prelude::*;

use super::{
    answer::{self, Lines, People},
    names::{Reader, coins, with_coins},
    paging::{Filters, Pages},
};
use dashboard_frame::{people::shown_members::ShownMember, visit::member_visit::Visit};
use guild_economy::marketplace::{listings as route, withdrawal::LONGEST_REASON};
use tools::{
    figures::measures::PageTab,
    forms::form_choices::Select,
    writing::translated_texts::{text, text_with},
};

const MINUTES_PER_HOUR: i64 = 60;
const HOURS_PER_DAY: i64 = 24;

#[derive(Serialize)]
pub struct Listings {
    search: String,
    /// The one the search keeps; empty for all of them.
    kind: &'static str,
    kinds: Vec<PageTab>,
    sorts: Select,
    cards: Vec<Card>,
    pages: Option<Pages>,
    longest_reason: usize,
}

#[derive(Serialize)]
struct Card {
    id: String,
    item: String,
    quantity: i64,
    kind: String,
    price: String,
    bid: Option<Bid>,
    buyout: Option<String>,
    left: String,
    seller: ShownMember,
    /// The title of the window it is withdrawn from; `None` for who may not.
    withdraws: Option<String>,
}

#[derive(Serialize)]
struct Bid {
    label: String,
    bidder: Option<ShownMember>,
}

#[derive(Serialize)]
pub struct Sales {
    search: String,
    rows: Vec<Row>,
    pages: Option<Pages>,
}

#[derive(Serialize)]
struct Row {
    item: String,
    quantity: i64,
    price: String,
    tax: Option<String>,
    date: String,
    seller: ShownMember,
    buyer: ShownMember,
}

/// `None` when they can't be read.
pub async fn on_sale(
    visit: &Visit,
    reader: &Reader<'_>,
    mut filters: Filters<'_>,
    may_withdraw: bool,
) -> Option<Listings> {
    let read = |asked| route::read(visit.engine(), visit.member.clone(), asked);
    let found: Lines<answer::Listing> = filters.read(read).await?;
    let rows = found.rows.iter();
    Some(Listings {
        search: filters.search().to_string(),
        kind: filters.kind(),
        kinds: filters.kinds(),
        sorts: filters.sorts(),
        cards: rows
            .map(|listing| card(listing, &found.members, reader, may_withdraw))
            .collect(),
        pages: filters.pages(&found),
        longest_reason: LONGEST_REASON,
    })
}

/// `None` when they can't be read.
pub async fn sold(visit: &Visit, reader: &Reader<'_>, mut filters: Filters<'_>) -> Option<Sales> {
    let read = |asked| route::read_history(visit.engine(), visit.member.clone(), asked);
    let found: Lines<answer::Sale> = filters.read(read).await?;
    let rows = found.rows.iter().map(|sale| Row {
        item: sale.copy.shown_name(),
        quantity: sale.quantity,
        price: coins(sale.price),
        tax: unless_none(sale.tax).map(|tax| with_coins("mar_sale_tax", tax)),
        date: reader.day(&sale.created_at),
        seller: reader.member(&sale.seller_id, &found.members),
        buyer: reader.member(&sale.buyer_id, &found.members),
    });
    Some(Sales {
        search: filters.search().to_string(),
        rows: rows.collect(),
        pages: filters.pages(&found),
    })
}

fn unless_none(amount: Option<i64>) -> Option<i64> {
    amount.filter(|amount| *amount != 0)
}

fn card(
    listing: &answer::Listing,
    people: &People,
    reader: &Reader<'_>,
    may_withdraw: bool,
) -> Card {
    let item = listing.copy.shown_name();
    let is_auction = listing.kind == "AUCTION";
    let bidder = listing.bidder_id.as_deref();
    Card {
        id: listing.id.clone(),
        quantity: listing.quantity,
        kind: text(if is_auction {
            "mar_type_auction"
        } else {
            "mar_type_buy_now"
        }),
        price: coins(listing.price),
        bid: unless_none(listing.current_bid).map(|bid| Bid {
            label: with_coins("mar_current_bid", bid),
            bidder: bidder.map(|bidder| reader.member(bidder, people)),
        }),
        buyout: unless_none(listing.buyout_price).map(|price| with_coins("mar_buyout", price)),
        left: time_left(listing.expires_at),
        seller: reader.member(&listing.seller_id, people),
        withdraws: may_withdraw.then(|| text_with("mar_withdraw_title", &[("item", &item)])),
        item,
    }
}

fn time_left(end: DateTime<Utc>) -> String {
    let minutes = (end - Utc::now()).num_minutes();
    let hours = minutes / MINUTES_PER_HOUR;
    let (name, unit, left) = if minutes <= 0 {
        return text("mar_expired");
    } else if hours < 1 {
        ("mar_minutes_left", "minutes", minutes)
    } else if hours > HOURS_PER_DAY {
        ("mar_days_left", "days", hours / HOURS_PER_DAY)
    } else {
        ("mar_hours_left", "hours", hours)
    };
    text_with(name, &[(unit, &left.to_string())])
}
