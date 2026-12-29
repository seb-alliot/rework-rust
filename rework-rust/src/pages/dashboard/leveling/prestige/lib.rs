//! `/dashboard/{guild_id}/prestige`: the ranking by prestige points, which
//! members earn with their XP and lose when they stay away. Each tab saves its
//! own settings.
mod answer;
mod ladder_curve;
mod routes;
mod steps;
mod tab_pages;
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
    layout::{
        page_frame::{self, Shell},
        page_module::PageModule,
    },
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use guild_core::access::Own;
use guild_prestige::{formulaires::RankingSettings, overview};
use tab_pages::announcements::Announcements;
use tab_pages::events::Events;
use tab_pages::gains::GainsTab;
use tab_pages::ladder::LadderTab;
use tab_pages::leaderboard::Board;
use tab_pages::population::show_population;
use tab_pages::presets::Home;
use tab_pages::{announcements, events, gains, ladder, leaderboard, presets};
use tools::{
    answers::route_answers::read_answer,
    figures::measures::CountedTab,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, number, text},
    },
};
pub use writes::{
    adjust_points, cancel_event, change_roles, create_channel, link_role, preview_decay, read_sync,
    save, save_place, save_switches,
};

const TEMPLATE: &str = "pages/dashboard/leveling/prestige.html";
/// What the tabs and the forms change, for htmx.
const PART: &str = "pages/dashboard/leveling/_prestige_content.html";
const PATH: &str = "/prestige";
const MODULE: &str = "prestige";
/// A tier whose color the bot didn't write as `#rrggbb`.
const USUAL_COLOR: &str = "#9aa5b1";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Home,
    Gains,
    Ladder,
    Announcements,
    Events,
    Leaderboard,
}

impl Tab {
    /// The presets are the way in, not one of the tabs.
    const SHOWN: [(Self, &'static str, &'static str, &'static str); 5] = [
        (Self::Gains, "gains", "prg_tab_gains", "bar-chart"),
        (Self::Ladder, "echelle", "prg_tab_ladder", "shield"),
        (
            Self::Announcements,
            "annonces",
            "prg_tab_announcements",
            "bell",
        ),
        (Self::Events, "evenements", "prg_tab_events", "zap"),
        (
            Self::Leaderboard,
            "classement",
            "prg_tab_leaderboard",
            "crown",
        ),
    ];

    /// Any other name opens the presets.
    fn named(name: Option<&str>) -> Self {
        Self::SHOWN
            .into_iter()
            .find_map(|(tab, each, ..)| (Some(each) == name).then_some(tab))
            .unwrap_or(Self::Home)
    }

    fn address(self, guild_id: &str) -> String {
        let shown = Self::SHOWN.iter().find(|(tab, ..)| *tab == self);
        match shown {
            Some((_, name, ..)) => link_to(guild_id, &format!("{PATH}/{name}")),
            None => link_to(guild_id, PATH),
        }
    }
}

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

/// What the ranking is asked: a name, a page, `global` for the ranking across
/// the servers, and the member whose file is open.
#[derive(Default, Deserialize)]
pub struct Asked {
    q: Option<String>,
    page: Option<i64>,
    vue: Option<String>,
    membre: Option<String>,
}

/// What `pages/dashboard/leveling/_prestige_content.html` shows.
#[derive(Serialize)]
struct PrestigePage<'a> {
    address: String,
    is_off: bool,
    may_manage: bool,
    module: PageModule,
    /// To the detailed settings, or back to the presets.
    other_side: String,
    is_home: bool,
    tabs: Vec<CountedTab>,
    /// One of them, the tab's; none when the ranking can't be read.
    home: Option<Home>,
    gains: Option<GainsTab>,
    ladder: Option<LadderTab<'a>>,
    announcements: Option<Announcements>,
    events: Option<Events<'a>>,
    board: Option<Board>,
    text: &'static Texts,
}

/// What every answer of the page reads.
struct Loaded {
    /// `None` for a part, which htmx asks for.
    shell: Option<Shell>,
    is_off: bool,
    module: PageModule,
    may_manage: bool,
    /// `None` when it can't be read.
    overview: Option<Overview>,
}

pub async fn prestige(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = tab_in(in_path);
    let Query(asked) = asked.unwrap_or_default();
    let Some(loaded) = load(&engine, &visit, &request.headers).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    show(&engine, &visit, request, tab, &asked, loaded, None).await
}

fn tab_in(in_path: Result<Path<InPath>, PathRejection>) -> Tab {
    let name = in_path.ok().and_then(|Path(InPath { tab })| tab);
    Tab::named(name.as_deref())
}

/// `None` for a server the database doesn't know.
async fn load(
    engine: &AEngine,
    visit: &Visit,
    headers: &HeaderMap,
) -> Result<Option<Loaded>, Failure> {
    let Some((shell, state)) = page_frame::load_asked(engine, &visit.member, PATH, headers).await?
    else {
        return Ok(None);
    };
    let is_off = state.is_off(MODULE);
    Ok(Some(Loaded {
        may_manage: visit.member.access.can_manage_settings() || state.may_configure(MODULE),
        overview: if is_off {
            None
        } else {
            read_overview(visit).await
        },
        module: PageModule::of(&state, visit.guild_id(), MODULE, PATH),
        is_off,
        shell,
    }))
}

/// `None` when it can't be read.
async fn read_overview(visit: &Visit) -> Option<Overview> {
    read_answer(async { overview::read(visit.engine(), Own(visit.member.clone())).await }).await
}

/// The page, or its part for htmx.
fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
    asked: &Asked,
    loaded: Loaded,
    refused: Option<RankingSettings>,
) -> impl Future<Output = Result<Response, Failure>> {
    Box::pin(async move {
        let id = visit.guild_id();
        let Loaded {
            shell,
            is_off,
            module,
            may_manage,
            overview,
        } = loaded;
        let is_home = tab == Tab::Home;
        // Read once, by the tab that shows them.
        let roles;
        let count = overview
            .as_ref()
            .map(|overview| overview.stats.ranked_members)
            .filter(|count| *count > 0);
        let mut page = PrestigePage {
            address: link_to(id, PATH),
            is_off,
            may_manage,
            module,
            other_side: if is_home { Tab::Gains } else { Tab::Home }.address(id),
            is_home,
            tabs: Tab::SHOWN
                .into_iter()
                .map(|(each, _, label, icon)| CountedTab {
                    label: text(label),
                    icon,
                    href: each.address(id),
                    active: each == tab,
                    count: count.filter(|_| each == Tab::Leaderboard).map(number),
                })
                .collect(),
            home: None,
            gains: None,
            ladder: None,
            announcements: None,
            events: None,
            board: None,
            text: kept_texts(texts::TEXTS),
        };
        if let Some(overview) = &overview {
            match tab {
                Tab::Home => {
                    roles = server_choices::roles(visit).await;
                    page.home = Some(presets::load(visit, overview, roles.as_deref(), &request));
                }
                Tab::Gains => {
                    page.gains = Some(gains::load(overview, &request, refused));
                }
                Tab::Ladder => {
                    roles = server_choices::roles(visit).await;
                    page.ladder = Some(ladder::load(overview, roles.as_deref(), &request, refused));
                }
                Tab::Announcements => {
                    let channels = server_choices::text_channels(visit).await;
                    page.announcements =
                        Some(announcements::load(overview, channels, &request, refused));
                }
                Tab::Events => {
                    let zone = visit.timezone(engine).await?;
                    let channels = server_choices::text_channels(visit).await;
                    page.events = Some(events::load(overview, channels, &zone, &request));
                }
                Tab::Leaderboard => {
                    let zone = visit.timezone(engine).await?;
                    let board = leaderboard::load(visit, overview, asked, &zone, &request);
                    page.board = Some(board.await);
                }
            }
        }
        let template = if shell.is_some() { TEMPLATE } else { PART };
        Ok(render_page(
            request,
            template,
            shell.as_ref(),
            "prestige",
            &page,
        ))
    })
}

/// `color` when it is `#rrggbb`: it goes in a style.
fn safe_color(color: &str) -> &str {
    let is_hex = color.len() == 7
        && color.starts_with('#')
        && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit());
    if is_hex { color } else { USUAL_COLOR }
}
