//! `/dashboard/{guild_id}/clans`: the teams the members are spread over, the
//! points they earn for them season after season, and the bets in those points.
mod answer;
mod bets;
mod clan_list;
mod danger_zone;
mod points;
mod seasons;
mod texts;

use std::hash::{DefaultHasher, Hash, Hasher};

use runique::{axum::extract::rejection::PathRejection, prelude::*};
use serde_json::Value;

use crate::common::response::Failure;
use crate::discord::server;
use crate::guild::channels;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice},
        measures::PageTab,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};
use answer::Overview;
use bets::BetsTab;
use clan_list::ClanList;
use danger_zone::DangerZone;
use points::PointsTab;
use seasons::Seasons;

const TEMPLATE: &str = "pages/dashboard/leveling/clans.html";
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
}

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

/// What `pages/dashboard/leveling/clans.html` shows.
#[derive(Serialize)]
struct ClansPage {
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
) -> Result<Response, Failure> {
    let in_path = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let Some((shell, state)) = page_frame::load(&engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let tab = Tab::named(in_path.as_deref());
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
        is_off,
        may_manage,
        modules: link_to(id, "/modules"),
        tabs: Tab::ALL
            .into_iter()
            .map(|(each, name, label, icon)| PageTab {
                label: text(label),
                icon,
                href: link_to(id, &format!("{PATH}{name}")),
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
                let places = places(&visit).await;
                let roles = form_choices::roles(&visit).await.unwrap_or_default();
                page.list = Some(clan_list::load(&visit, overview, places, roles));
            }
            Tab::Seasons => page.seasons = Some(seasons::load(overview)),
            Tab::Points => page.points = Some(points::load(&visit, overview).await),
            Tab::Bets => {
                let places = places(&visit).await;
                let roles = form_choices::roles(&visit).await.unwrap_or_default();
                page.bets = Some(bets::load(&visit, overview, places, roles).await);
            }
            Tab::Admin => page.admin = Some(danger_zone::load(overview)),
        }
    }
    Ok(visit.show(TEMPLATE, &shell, "clans", &page).await)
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
        let word = text(word);
        Self {
            question: [
                text("clan_validation_required_title"),
                description.to_string(),
                text_with("clan_type_to_confirm_label", &[("word", &word)]),
            ]
            .join("\n\n"),
            word,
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
