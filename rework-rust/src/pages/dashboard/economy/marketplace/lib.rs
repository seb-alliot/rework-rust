//! `/dashboard/{guild_id}/marketplace`: what the members sell to each other, and
//! their past sales on `/history`.
mod market;
mod routes;

use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use base::common::web::response::Failure;
use guild_economy::objects::marketplace;
use market::{Content, Market};
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        answers::route_answers::read_answer,
        forms::htmx_forms::is_from_htmx,
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, texts, without_custom_emoji},
    },
};

pub use routes::routes;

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
