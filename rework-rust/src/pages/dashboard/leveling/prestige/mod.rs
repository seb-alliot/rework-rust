//! `/dashboard/{guild_id}/prestige`: the ranking by prestige points, which
//! members earn with their XP and lose when they stay away. Each tab saves its
//! own settings.
mod announcements;
mod answer;
mod events;
mod gains;
mod ladder;
mod ladder_curve;
mod leaderboard;
mod presets;
mod steps;
mod texts;
mod tier_roles;
mod writes;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use crate::common::response::Failure;
use crate::formulaires::prestige::{PointGains, TierLadder, TierMessages};
use crate::pages::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        form_choices,
        htmx_forms::is_from_htmx,
        measures::CountedTab,
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, number, text, texts},
    },
};
use announcements::Announcements;
use answer::Overview;
use events::Events;
use gains::GainsTab;
use ladder::LadderTab;
use leaderboard::Board;
use presets::Home;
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
struct PrestigePage {
    address: String,
    api: String,
    is_off: bool,
    may_manage: bool,
    modules: String,
    /// To the detailed settings, or back to the presets.
    other_side: String,
    is_home: bool,
    tabs: Vec<CountedTab>,
    /// One of them, the tab's; none when the bot doesn't answer.
    home: Option<Home>,
    gains: Option<GainsTab>,
    ladder: Option<LadderTab>,
    announcements: Option<Announcements>,
    events: Option<Events>,
    board: Option<Board>,
    text: Texts,
}

/// What every answer of the page reads.
struct Loaded {
    shell: Shell,
    is_off: bool,
    may_manage: bool,
    /// `None` when the bot doesn't answer.
    overview: Option<Overview>,
}

/// The form of a tab that was refused.
enum Refused {
    Gains(PointGains),
    Ladder(TierLadder),
    Messages(TierMessages),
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
    let Some(loaded) = load(&engine, &visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    show(&engine, &visit, request, tab, &asked, loaded, None).await
}

fn tab_in(in_path: Result<Path<InPath>, PathRejection>) -> Tab {
    let name = in_path.ok().and_then(|Path(InPath { tab })| tab);
    Tab::named(name.as_deref())
}

/// `None` for a server the database doesn't know.
async fn load(engine: &AEngine, visit: &Visit) -> Result<Option<Loaded>, Failure> {
    let Some((shell, state)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(None);
    };
    let is_off = state.is_off(MODULE);
    Ok(Some(Loaded {
        may_manage: visit.member.access.can_manage_settings() || state.may_configure(MODULE),
        overview: if is_off {
            None
        } else {
            visit.ask_bot::<Overview>("/ranked").await
        },
        is_off,
        shell,
    }))
}

/// The page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
    asked: &Asked,
    loaded: Loaded,
    refused: Option<Refused>,
) -> Result<Response, Failure> {
    let id = visit.guild_id();
    let Loaded {
        shell,
        is_off,
        may_manage,
        overview,
    } = loaded;
    let is_home = tab == Tab::Home;
    let count = overview
        .as_ref()
        .map(|overview| overview.stats.ranked_members)
        .filter(|count| *count > 0);
    let mut page = PrestigePage {
        address: link_to(id, PATH),
        api: format!("/api/dashboard/guilds/{id}/ranked"),
        is_off,
        may_manage,
        modules: link_to(id, "/modules"),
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
        text: texts(texts::TEXTS),
    };
    if let Some(overview) = &overview {
        match tab {
            Tab::Home => {
                let roles = form_choices::roles(visit).await;
                page.home = Some(presets::load(visit, overview, roles.as_deref(), &request));
            }
            Tab::Gains => {
                let sent = match refused {
                    Some(Refused::Gains(form)) => Some(form),
                    _ => None,
                };
                page.gains = Some(gains::load(overview, &request, sent));
            }
            Tab::Ladder => {
                let roles = form_choices::roles(visit).await;
                let sent = match refused {
                    Some(Refused::Ladder(form)) => Some(form),
                    _ => None,
                };
                page.ladder = Some(ladder::load(overview, roles.as_deref(), &request, sent));
            }
            Tab::Announcements => {
                let channels = form_choices::text_channels(visit).await;
                let sent = match refused {
                    Some(Refused::Messages(form)) => Some(form),
                    _ => None,
                };
                page.announcements = Some(announcements::load(overview, channels, &request, sent));
            }
            Tab::Events => {
                let zone = visit.timezone(engine).await?;
                let channels = form_choices::text_channels(visit).await;
                page.events = Some(events::load(overview, channels, &zone, &request));
            }
            Tab::Leaderboard => {
                let zone = visit.timezone(engine).await?;
                let board = leaderboard::load(visit, overview, asked, &zone, &request);
                page.board = Some(board.await);
            }
        }
    }
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "prestige", &page))
}

/// `color` when it is `#rrggbb`: it goes in a style.
fn safe_color(color: &str) -> &str {
    let is_hex = color.len() == 7
        && color.starts_with('#')
        && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit());
    if is_hex { color } else { USUAL_COLOR }
}
