//! The offers and the sales, as the page shows them.
use runique::chrono_tz::Tz;
use runique::prelude::*;
use std::borrow::Cow;

use super::{Answer, HISTORY, Listing, PATH, Person};
use tools::{
    figures::measures::PageTab,
    page::page_links::link_to,
    writing::translated_texts::{day, number, text, text_with},
};

#[derive(Serialize)]
pub(super) struct Content<'a> {
    listed: String,
    sold: String,
    volume: String,
    tabs: [PageTab; 2],
    /// `None` on the other tab.
    listings: Option<Vec<ListingCard<'a>>>,
    sales: Option<Vec<SaleRow<'a>>>,
}

#[derive(Serialize)]
struct ListingCard<'a> {
    item: String,
    quantity: i64,
    price: String,
    status: Cow<'a, str>,
    status_tone: &'static str,
    kind: String,
    bid: Option<String>,
    left: String,
    seller: Trader<'a>,
}

#[derive(Serialize)]
struct SaleRow<'a> {
    item: String,
    quantity: i64,
    price: String,
    date: String,
    seller: Trader<'a>,
    buyer: Trader<'a>,
}

#[derive(Serialize)]
struct Trader<'a> {
    name: &'a str,
    avatar_url: Option<&'a str>,
    /// `None` for who can't see the members.
    file: Option<String>,
}

/// Who trades, and whether their file may be opened.
pub(super) struct Market<'a> {
    pub(super) members: &'a HashMap<String, Person>,
    pub(super) guild_id: &'a str,
    pub(super) shows_files: bool,
}

impl<'a> Market<'a> {
    pub(super) fn content(&self, answer: &'a Answer, is_history: bool, zone: &Tz) -> Content<'a> {
        let tab = |label: &str, icon, path: &str, count: usize, active| PageTab {
            label: format!("{} · {count}", text(label)),
            icon,
            href: link_to(self.guild_id, path),
            active,
        };
        Content {
            listed: answer.active_listings.len().to_string(),
            sold: number(answer.total_transactions),
            volume: number(answer.total_volume),
            tabs: [
                tab(
                    "mar_tab_listings_label",
                    "grid",
                    PATH,
                    answer.active_listings.len(),
                    !is_history,
                ),
                tab(
                    "mar_tab_history_label",
                    "clock",
                    &format!("{PATH}/{HISTORY}"),
                    answer.recent_transactions.len(),
                    is_history,
                ),
            ],
            listings: (!is_history).then(|| {
                answer
                    .active_listings
                    .iter()
                    .map(|listing| self.card(listing))
                    .collect()
            }),
            sales: is_history.then(|| {
                answer
                    .recent_transactions
                    .iter()
                    .map(|sale| SaleRow {
                        item: sale.entry.item_name(),
                        quantity: sale.entry.quantity,
                        price: coins("mar_price_coins", "price", sale.entry.price),
                        date: day(&sale.created_at, zone),
                        seller: self.trader(&sale.entry.seller_id),
                        buyer: self.trader(&sale.buyer_id),
                    })
                    .collect()
            }),
        }
    }

    fn card(&self, listing: &'a Listing) -> ListingCard<'a> {
        let (status, status_tone) = match listing.status.as_str() {
            "ACTIVE" => (text("mar_status_active").into(), "success"),
            "SOLD" => (text("mar_status_sold").into(), "primary"),
            "CANCELLED" => (text("mar_status_cancelled").into(), "neutral"),
            "EXPIRED" => (text("mar_status_expired").into(), "warning"),
            other => (Cow::Borrowed(other), "neutral"),
        };
        let is_auction = listing.kind == "AUCTION";
        ListingCard {
            item: listing.entry.item_name(),
            quantity: listing.entry.quantity,
            price: coins("mar_price_coins", "price", listing.entry.price),
            status,
            status_tone,
            kind: text(if is_auction {
                "mar_type_auction"
            } else {
                "mar_type_buy_now"
            }),
            bid: listing
                .current_bid
                .filter(|bid| is_auction && *bid > 0)
                .map(|bid| coins("mar_current_bid", "amount", bid)),
            left: time_left(listing.expires_at),
            seller: self.trader(&listing.entry.seller_id),
        }
    }

    fn trader(&self, id: &'a str) -> Trader<'a> {
        let person = self.members.get(id);
        Trader {
            name: person
                .and_then(|person| person.display_name.as_deref())
                .unwrap_or(id),
            avatar_url: person.and_then(|person| person.avatar_url.as_deref()),
            file: self
                .shows_files
                .then(|| link_to(self.guild_id, &format!("/members/{id}"))),
        }
    }
}

fn coins(name: &str, key: &str, amount: i64) -> String {
    text_with(name, &[(key, &number(amount))])
}

fn time_left(end: DateTime<Utc>) -> String {
    let hours = (end - Utc::now()).num_hours();
    if end <= Utc::now() {
        text("mar_expired")
    } else if hours > 24 {
        text_with("mar_days_left", &[("days", &(hours / 24).to_string())])
    } else {
        text_with("mar_hours_left", &[("hours", &hours.to_string())])
    }
}
