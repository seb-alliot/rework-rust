//! `/dashboard/{guild_id}/marketplace`: what the members sell to each other, and
//! their past sales on `/history`.
use chrono_tz::Tz;
use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use crate::common::response::Failure;
use crate::guild::economy::marketplace;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::is_from_htmx,
        measures::PageTab,
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, day, number, text, text_with, texts, without_custom_emoji},
    },
};

const TEMPLATE: &str = "pages/dashboard/economy/marketplace.html";
/// What the tabs change, for htmx.
const PART: &str = "pages/dashboard/economy/_marketplace_content.html";
const PATH: &str = "/marketplace";
const HISTORY: &str = "history";
const MODULE: &str = "marketplace";

const TEXTS: &[&str] = &[
    "mar_active_listings_stat",
    "mar_empty_history_desc",
    "mar_empty_history_title",
    "mar_empty_listings_desc",
    "mar_empty_listings_title",
    "mar_load_error",
    "mar_page_desc",
    "mar_page_title",
    "mar_total_tx_stat",
    "mar_total_volume_stat",
    "mp_module_off_title",
    "nav_modules",
];

#[derive(Deserialize)]
pub struct Tab {
    tab: Option<String>,
}

/// `/marketplace`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    active_listings: Vec<Listing>,
    recent_transactions: Vec<Sale>,
    total_transactions: i64,
    total_volume: i64,
    #[serde(default)]
    members: HashMap<String, Person>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listing {
    #[serde(flatten)]
    entry: Entry,
    #[serde(rename = "type")]
    kind: String,
    status: String,
    current_bid: Option<i64>,
    expires_at: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sale {
    #[serde(flatten)]
    entry: Entry,
    buyer_id: String,
    created_at: DateTime<Utc>,
}

/// What a listing and a sale share.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    seller_id: String,
    item_id: String,
    quantity: i64,
    price: i64,
    /// How many times it was forged.
    upgrade: Option<i64>,
    item: Option<Item>,
}

#[derive(Deserialize)]
struct Item {
    name: String,
    #[serde(default)]
    emoji: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Person {
    display_name: Option<String>,
    avatar_url: Option<String>,
}

/// What `pages/dashboard/economy/marketplace.html` shows.
#[derive(Serialize)]
struct MarketplacePage {
    is_off: bool,
    modules: String,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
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

pub async fn marketplace(
    Extension(engine): Extension<AEngine>,
    tab: Result<Path<Tab>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let is_history = match tab.ok().and_then(|Path(Tab { tab })| tab).as_deref() {
        None => false,
        Some(HISTORY) => true,
        Some(_) => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let (shell, answer, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Answer>(marketplace::read(visit.engine(), visit.member.clone())),
        visit.timezone(&engine),
    );
    let (Some((shell, state)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let page = MarketplacePage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        content: answer.map(|answer| {
            let market = Market {
                members: &answer.members,
                guild_id: id,
                shows_files: state.may_view("members"),
            };
            market.content(&answer, is_history, &zone)
        }),
        text: texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "market", &page))
}

/// Who trades, and whether their file may be opened.
struct Market<'a> {
    members: &'a HashMap<String, Person>,
    guild_id: &'a str,
    shows_files: bool,
}

impl Market<'_> {
    fn content(&self, answer: &Answer, is_history: bool, zone: &Tz) -> Content {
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

impl Entry {
    /// `⚔️ Sword +2`.
    fn item_name(&self) -> String {
        let name = match &self.item {
            Some(item) => {
                let emoji = without_custom_emoji(item.emoji.as_deref().unwrap_or_default());
                format!("{emoji} {}", item.name).trim().to_string()
            }
            None => self.item_id.clone(),
        };
        match self.upgrade {
            Some(upgrade) if upgrade > 0 => format!("{name} +{upgrade}"),
            _ => name,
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
