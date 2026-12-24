//! The offers and the sales, as the page shows them.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{Answer, HISTORY, Listing, PATH, Person};
use pages_core::dashboard::shared::{
    figures::measures::PageTab,
    page::page_links::link_to,
    writing::translated_texts::{day, number, text, text_with},
};

#[derive(Serialize)]
pub(super) struct Content {
    listed: String,
    sold: String,
    volume: String,
    tabs: Vec<PageTab>,
    /// `None` on the other tab.
    listings: Option<Vec<ListingCard>>,
    sales: Option<Vec<SaleRow>>,
}

#[derive(Serialize)]
struct ListingCard {
    item: String,
    quantity: i64,
    price: String,
    status: String,
    status_tone: &'static str,
    kind: String,
    bid: Option<String>,
    left: String,
    seller: Trader,
}

#[derive(Serialize)]
struct SaleRow {
    item: String,
    quantity: i64,
    price: String,
    date: String,
    seller: Trader,
    buyer: Trader,
}

#[derive(Serialize)]
struct Trader {
    name: String,
    avatar_url: Option<String>,
    /// `None` for who can't see the members.
    file: Option<String>,
}

/// Who trades, and whether their file may be opened.
pub(super) struct Market<'a> {
    pub(super) members: &'a HashMap<String, Person>,
    pub(super) guild_id: &'a str,
    pub(super) shows_files: bool,
}

impl Market<'_> {
    pub(super) fn content(&self, answer: &Answer, is_history: bool, zone: &Tz) -> Content {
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
            tabs: vec![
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

    fn card(&self, listing: &Listing) -> ListingCard {
        let (status, status_tone) = match listing.status.as_str() {
            "ACTIVE" => (text("mar_status_active"), "success"),
            "SOLD" => (text("mar_status_sold"), "primary"),
            "CANCELLED" => (text("mar_status_cancelled"), "neutral"),
            "EXPIRED" => (text("mar_status_expired"), "warning"),
            other => (other.to_string(), "neutral"),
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

    fn trader(&self, id: &str) -> Trader {
        let person = self.members.get(id);
        Trader {
            name: person
                .and_then(|person| person.display_name.clone())
                .unwrap_or_else(|| id.to_string()),
            avatar_url: person.and_then(|person| person.avatar_url.clone()),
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
