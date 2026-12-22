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

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::*,
};

use crate::common::response::Failure;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices,
        measures::CountedTab,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, number, text, text_with, texts},
    },
};
use announcements::Announcements;
use answer::Overview;
use events::Events;
use gains::GainsTab;
use ladder::LadderTab;
use leaderboard::Board;
use presets::Home;

const TEMPLATE: &str = "pages/dashboard/leveling/prestige.html";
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

/// What `pages/dashboard/leveling/prestige.html` shows.
#[derive(Serialize)]
struct PrestigePage {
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
    /// Said after a save that moved members to another tier.
    retiered: String,
    text: Texts,
}

pub async fn prestige(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let in_path = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let Query(asked) = asked.unwrap_or_default();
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
        visit.ask_bot::<Overview>("/ranked").await
    };
    let is_home = tab == Tab::Home;
    let count = overview
        .as_ref()
        .map(|overview| overview.stats.ranked_members)
        .filter(|count| *count > 0);
    let mut page = PrestigePage {
        is_off,
        may_manage,
        modules: link_to(id, "/modules"),
        other_side: link_to(id, if is_home { "/prestige/gains" } else { PATH }),
        is_home,
        tabs: Tab::SHOWN
            .into_iter()
            .map(|(each, name, label, icon)| CountedTab {
                label: text(label),
                icon,
                href: link_to(id, &format!("{PATH}/{name}")),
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
        retiered: text_with("prg_saved_retiered", &[("count", "{retiered}")]),
        text: texts(texts::TEXTS),
    };
    if let Some(overview) = &overview {
        match tab {
            Tab::Home => {
                let roles = form_choices::roles(&visit).await;
                page.home = Some(presets::load(&visit, overview, roles.as_deref()));
            }
            Tab::Gains => page.gains = Some(gains::load(overview)),
            Tab::Ladder => {
                let roles = form_choices::roles(&visit).await;
                page.ladder = Some(ladder::load(overview, roles.as_deref()));
            }
            Tab::Announcements => {
                let channels = form_choices::text_channels(&visit).await;
                page.announcements = Some(announcements::load(overview, channels));
            }
            Tab::Events => {
                let zone = visit.timezone(&engine).await?;
                let channels = form_choices::text_channels(&visit).await;
                page.events = Some(events::load(overview, channels, &zone));
            }
            Tab::Leaderboard => {
                let zone = visit.timezone(&engine).await?;
                page.board = Some(leaderboard::load(&visit, overview, &asked, &zone).await);
            }
        }
    }
    Ok(visit.show(TEMPLATE, &shell, "prestige", &page).await)
}

/// `color` when it is `#rrggbb`: it goes in a style.
fn safe_color(color: &str) -> &str {
    let is_hex = color.len() == 7
        && color.starts_with('#')
        && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit());
    if is_hex { color } else { USUAL_COLOR }
}
