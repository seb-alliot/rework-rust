//! `/dashboard/{guild_id}/marketplace`: what the members sell to each other, their past
//! sales, what these come to and the rules of the market. The address holds the filters.
mod answer;
mod lines;
mod names;
mod paging;
mod routes;
mod rules;
mod statistics;
mod texts;
mod writes;

pub use routes::routes;
use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use answer::Overview;
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    people::shown_members::MemberFiles,
    visit::member_visit::{Visit, render_page},
};
use guild_economy::marketplace::overview;
use lines::{Listings, Sales};
use names::Reader;
use paging::Filters;
use rules::Rules;
use statistics::Statistics;
use tools::{
    answers::route_answers::read_answer,
    figures::measures::PageTab,
    page::page_links::link_to,
    writing::translated_texts::{Texts, number, text, texts},
};
pub use writes::{save_rules, withdraw};

const TEMPLATE: &str = "pages/dashboard/economy/marketplace.html";
/// What the tabs, the filters and the forms change: alone when htmx asks.
const PART: &str = "pages/dashboard/economy/_marketplace_content.html";
const PATH: &str = "/marketplace";
const MODULE: &str = "marketplace";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Listings,
    History,
    Statistics,
    Rules,
}

impl Tab {
    const ALL: [(Self, &'static str, &'static str, &'static str); 4] = [
        (Self::Listings, "", "mar_tab_listings_label", "grid"),
        (Self::History, "history", "mar_tab_history_label", "clock"),
        (Self::Statistics, "stats", "mar_tab_stats", "bar-chart"),
        (Self::Rules, "settings", "mar_tab_settings", "settings"),
    ];
}

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

/// What the address may ask, each tab reading its own.
#[derive(Default, Deserialize)]
pub struct Asked {
    search: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    sort: Option<String>,
    /// From 1.
    page: Option<String>,
    days: Option<String>,
}

/// What `pages/dashboard/economy/marketplace.html` shows.
#[derive(Serialize)]
struct MarketplacePage {
    /// Where the forms go.
    address: String,
    is_off: bool,
    module: PageModule,
    /// `None` when they can't be read.
    totals: Option<Totals>,
    tabs: Vec<PageTab>,
    /// One of them, the tab's; none when it can't be read.
    listings: Option<Listings>,
    sales: Option<Sales>,
    statistics: Option<Statistics>,
    rules: Option<Rules>,
    text: Texts,
}

#[derive(Serialize)]
struct Totals {
    on_sale: String,
    sales: String,
    volume: String,
    tax: String,
}

pub async fn marketplace(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let in_path = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let Query(asked) = asked.unwrap_or_default();
    let name = in_path.unwrap_or_default();
    show(&engine, &visit, request, &name, &asked).await
}

/// The tab `name` of the page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    name: &str,
    asked: &Asked,
) -> Result<Response, Failure> {
    let Some((tab, ..)) = Tab::ALL.into_iter().find(|(_, each, ..)| *each == name) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (shell, zone, totals) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        visit.timezone(engine),
        read_answer::<Overview>(overview::read(visit.engine(), visit.member.clone())),
    );
    let (Some((shell, state)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let access = visit.member.access;
    let mut page = MarketplacePage {
        address: link_to(id, PATH),
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
        totals: totals.map(Totals::of),
        tabs: Tab::ALL
            .into_iter()
            .map(|(each, name, label, icon)| PageTab {
                label: text(label),
                icon,
                href: address_of(id, name),
                active: each == tab,
            })
            .collect(),
        listings: None,
        sales: None,
        statistics: None,
        rules: None,
        text: texts(texts::TEXTS),
    };
    if !page.is_off {
        let reader = Reader {
            zone,
            files: MemberFiles::of(visit, &state),
        };
        let filters = Filters::of(id, name, asked);
        match tab {
            Tab::Listings => {
                let may_withdraw = state.may_settle(MODULE, access);
                page.listings = lines::on_sale(visit, &reader, filters, may_withdraw).await;
            }
            Tab::History => page.sales = lines::sold(visit, &reader, filters).await,
            Tab::Statistics => {
                page.statistics = statistics::load(visit, &reader, asked.days.as_deref()).await;
            }
            Tab::Rules => {
                let may_manage = access.can_manage_settings() || state.may_configure(MODULE);
                page.rules = rules::load(visit, may_manage).await;
            }
        }
    }
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "market",
        &page,
    ))
}

/// The address of a tab.
fn address_of(guild_id: &str, tab: &str) -> String {
    link_to(guild_id, format!("{PATH}/{tab}").trim_end_matches('/'))
}

impl Totals {
    fn of(overview: Overview) -> Self {
        Self {
            on_sale: number(overview.active_listings),
            sales: number(overview.total_transactions),
            volume: number(overview.total_volume),
            tax: number(overview.total_tax),
        }
    }
}
