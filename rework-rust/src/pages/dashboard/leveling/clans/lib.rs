//! `/dashboard/{guild_id}/clans`: the teams the members are spread over, the
//! points they earn for them season after season, and the bets in those points.
mod answer;
mod bets;
mod clan_list;
mod danger_zone;
mod points;
mod rebalance;
mod routes;
mod seasons;
mod texts;
mod writes;

pub use routes::routes;
use std::hash::{DefaultHasher, Hash, Hasher};

use runique::prelude::serde_json::Value;
use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use answer::Overview;
use base::{common::web::response::Failure, discord::server_content::server};
use bets::BetsTab;
use clan_list::ClanList;
use danger_zone::DangerZone;
use guild_channels as channels;
use pages_core::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        figures::measures::PageTab,
        forms::{
            form_choices::{self, Choice},
            htmx_forms::is_from_htmx,
        },
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, text, text_with, texts},
    },
};
use points::PointsTab;
pub use rebalance::{launch as launch_rebalance, preview as preview_rebalance};
use seasons::Seasons;
pub use writes::change_settings;
pub use writes::{
    act_on_all_clans, clear_debt, forget_planning, give_points, remove_clan, resume, save,
    save_clan,
};

const TEMPLATE: &str = "pages/dashboard/leveling/clans.html";
/// What the tabs and the forms change, for htmx.
const PART: &str = "pages/dashboard/leveling/_clans_content.html";
const PATH: &str = "/clans";
const MODULE: &str = "clans";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Clans,
    Seasons,
    Points,
    Bets,
    Admin,
}

impl Tab {
    /// Each with the end of its address, its text and its icon.
    const ALL: [(Self, &'static str, &'static str, &'static str); 5] = [
        (Self::Clans, "", "clan_tab_clans", "shield"),
        (Self::Seasons, "/seasons", "clan_tab_seasons", "calendar"),
        (Self::Points, "/points", "clan_tab_points", "sparkles"),
        (Self::Bets, "/bets", "clan_tab_bets", "coins"),
        (Self::Admin, "/admin", "clan_tab_admin", "settings"),
    ];

    /// Any other name opens the clans.
    fn named(name: Option<&str>) -> Self {
        Self::ALL
            .into_iter()
            .find_map(|(tab, each, ..)| (name == each.strip_prefix('/')).then_some(tab))
            .unwrap_or(Self::Clans)
    }

    /// Without its `/`; empty for the clans.
    fn name(self) -> &'static str {
        let shown = Self::ALL.iter().find(|(tab, ..)| *tab == self);
        let name = shown.map(|(_, name, ..)| *name).unwrap_or_default();
        name.trim_start_matches('/')
    }

    fn address(self, guild_id: &str) -> String {
        match self.name() {
            "" => link_to(guild_id, PATH),
            name => link_to(guild_id, &format!("{PATH}/{name}")),
        }
    }
}

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

/// What `pages/dashboard/leveling/_clans_content.html` shows.
#[derive(Serialize)]
struct ClansPage {
    address: String,
    /// Its name in the address; empty for the clans.
    tab: &'static str,
    is_off: bool,
    may_manage: bool,
    modules: String,
    tabs: Vec<PageTab>,
    /// The module is on, but a full reset stopped the clans.
    is_paused: bool,
    /// One of them, the tab's; none when the bot doesn't answer.
    list: Option<ClanList>,
    seasons: Option<Seasons>,
    points: Option<PointsTab>,
    bets: Option<BetsTab>,
    admin: Option<DangerZone>,
    text: Texts,
}

pub async fn clans(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = tab_in(in_path);
    show(&engine, &visit, request, tab).await
}

fn tab_in(in_path: Result<Path<InPath>, PathRejection>) -> Tab {
    let name = in_path.ok().and_then(|Path(InPath { tab })| tab);
    Tab::named(name.as_deref())
}

/// The page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
) -> Result<Response, Failure> {
    let Some((shell, page)) = load(engine, visit, &request, tab).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "clans", &page))
}

/// `None` for a server the database doesn't know.
async fn load(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    tab: Tab,
) -> Result<Option<(Shell, ClansPage)>, Failure> {
    let Some((shell, state)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(None);
    };
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let overview = if is_off {
        None
    } else {
        visit.ask_bot::<Overview>(PATH).await
    };
    let module_runs = state
        .modules
        .iter()
        .any(|module| module.id == MODULE && module.is_on());
    let mut page = ClansPage {
        address: link_to(id, PATH),
        tab: tab.name(),
        is_off,
        may_manage,
        modules: link_to(id, "/modules"),
        tabs: Tab::ALL
            .into_iter()
            .map(|(each, _, label, icon)| PageTab {
                label: text(label),
                icon,
                href: each.address(id),
                active: each == tab,
            })
            .collect(),
        is_paused: module_runs
            && overview
                .as_ref()
                .is_some_and(|overview| !overview.clans_enabled),
        list: None,
        seasons: None,
        points: None,
        bets: None,
        admin: None,
        text: texts(texts::TEXTS),
    };
    if let Some(overview) = &overview {
        match tab {
            Tab::Clans => {
                let places = places(visit).await;
                let roles = form_choices::roles(visit).await.unwrap_or_default();
                page.list = Some(clan_list::load(visit, overview, places, roles, request));
            }
            Tab::Seasons => {
                let zone = visit.timezone(engine).await?;
                page.seasons = Some(seasons::load(overview, &zone, request));
            }
            Tab::Points => page.points = Some(points::load(visit, overview, request).await),
            Tab::Bets => {
                let places = places(visit).await;
                let roles = form_choices::roles(visit).await.unwrap_or_default();
                page.bets = Some(bets::load(visit, overview, places, roles, request).await);
            }
            Tab::Admin => page.admin = Some(danger_zone::load(overview)),
        }
    }
    Ok(Some((shell, page)))
}

/// Where the bot may write: every such channel, and those among them that hold
/// plain messages.
#[derive(Default)]
struct Places {
    all: Vec<Choice>,
    written: Vec<Choice>,
}

/// Empty when Discord doesn't answer.
async fn places(visit: &Visit) -> Places {
    let Ok(server) = server::server(visit.guild_id()).await else {
        return Places::default();
    };
    let Some(server) = server.as_ref().as_ref() else {
        return Places::default();
    };
    let channels = channels::writable(server);
    let choice_of = |channel: &Value| Choice {
        id: channel["id"].as_str().unwrap_or_default().to_string(),
        name: format!("#{}", channel["name"].as_str().unwrap_or_default()),
    };
    Places {
        all: channels.iter().map(choice_of).collect(),
        written: channels
            .iter()
            .filter(|channel| !matches!(channel["type"].as_str(), Some("forum" | "media")))
            .map(choice_of)
            .collect(),
    }
}

/// What an action on every member asks first: its word is written to confirm.
#[derive(Serialize)]
struct Asked {
    question: String,
    word: String,
}

impl Asked {
    /// `word`: the name of its text.
    fn new(description: &str, word: &str) -> Self {
        Self {
            question: [
                text("clan_validation_required_title"),
                description.to_string(),
            ]
            .join("\n\n"),
            word: text(word),
        }
    }
}

/// `Saison 3`.
fn season_badge(overview: &Overview) -> String {
    text_with(
        "clan_season_badge",
        &[("n", &overview.current_clan_season.to_string())],
    )
}

/// What closing the season asks.
fn next_season() -> Asked {
    Asked::new(&text("clan_confirm_desc_reset"), "clan_confirm_word_reset")
}

/// Changes when `settings` do: the page of who isn't editing them opens again.
fn version_of(settings: &Value) -> String {
    let mut hasher = DefaultHasher::new();
    settings.to_string().hash(&mut hasher);
    format!("{:x}", hasher.finish())
}
