//! `/dashboard/{guild_id}/economy`: the currency of the server, the items of
//! its game, its shop, its black market and its players, each at its address.
mod answer;
mod black_market;
mod items;
mod page_content;
mod page_texts;
mod players;
pub mod quick_setup;
mod routes;
mod settings;
mod shop;
pub mod shop_writes;
pub mod writes;

use runique::{
    axum::{
        extract::rejection::{PathRejection, QueryRejection},
        response::Redirect,
    },
    http::request::Request as Page,
    prelude::*,
};

use base::common::web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use guild_economy as economy;
use page_content::{Known, emojis, show};
use tools::page::page_links::link_to;

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/economy/server_economy.html";

/// What the tabs and the forms change, for htmx.
const PART: &str = "pages/dashboard/economy/_server_economy_content.html";

const PATH: &str = "/economy";

/// The module, and the section of the dashboard.
const MODULE: &str = "economy";

/// They were tabs of this page: old links still lead to them.
const GAME_TABS: [&str; 10] = [
    "recettes",
    "bestiaire",
    "donjons",
    "tour",
    "peche",
    "raid",
    "quetes",
    "titres",
    "aventures",
    "guildes",
];

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Settings,
    Items,
    Shop,
    BlackMarket,
    Players,
}

impl Asked {
    /// Without what it opens: the list it was opened from.
    fn closed(self) -> Self {
        Self {
            kind: self.kind,
            q: self.q,
            page: self.page,
            ..Self::default()
        }
    }

    /// What follows the `?` of the address of the list.
    fn search(&self) -> String {
        if let Some(kind) = &self.kind {
            return format!("kind={}", urlencoding::encode(kind));
        }
        players::search_of(
            self.q.as_deref().unwrap_or_default(),
            self.page.unwrap_or(1),
        )
    }
}

impl Tab {
    const ALL: [Self; 5] = [
        Self::Settings,
        Self::Items,
        Self::Shop,
        Self::BlackMarket,
        Self::Players,
    ];

    /// As the Svelte dashboard names it in its address.
    fn path(self) -> &'static str {
        match self {
            Self::Settings => PATH,
            Self::Items => "/economy/items",
            Self::Shop => "/economy/boutique",
            Self::BlackMarket => "/economy/blackmarket",
            Self::Players => "/economy/players",
        }
    }

    fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Settings => ("eco_tab_config", "settings"),
            Self::Items => ("eco_tab_items", "package"),
            Self::Shop => ("eco_tab_shop", "shopping-bag"),
            Self::BlackMarket => ("eco_tab_blackmarket", "moon"),
            Self::Players => ("eco_tab_players", "users"),
        }
    }

    fn at(segment: &str) -> Option<Self> {
        if matches!(segment, "" | "config") {
            return Some(Self::Settings);
        }
        let is_there = |tab: &Self| tab.path().strip_prefix("/economy/") == Some(segment);
        Self::ALL.into_iter().find(is_there)
    }
}

#[derive(Default, Deserialize)]
pub struct Asked {
    /// The item or the player being written.
    edit: Option<String>,
    new: Option<String>,
    /// The kind of items listed.
    kind: Option<String>,
    /// The players looked for.
    q: Option<String>,
    page: Option<usize>,
    /// The player whose inventory is open.
    bag: Option<String>,
    /// The offer and the code being written, `new` for one more.
    offer: Option<String>,
    code: Option<String>,
}

#[derive(Deserialize)]
pub struct Segment {
    tab: Option<String>,
}

pub async fn economy(
    Extension(engine): Extension<AEngine>,
    segment: Result<Path<Segment>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let segment = segment.ok().and_then(|Path(Segment { tab })| tab);
    let segment = segment.unwrap_or_default();
    if GAME_TABS.contains(&segment.as_str()) {
        let game = link_to(visit.guild_id(), &format!("/rpg/{segment}"));
        return Ok(Redirect::to(&game).into_response());
    }
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, &segment, asked).await
}
