//! `/dashboard/{guild_id}/leveling`: how members earn XP, what each level asks for
//! and gives, and who is the first. Each tab saves its own settings.
mod announcements;
mod answer;
mod gains;
mod leaderboard;
mod level_curve;
mod presets;
mod progression;
mod steps;
mod texts;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::*,
};

use crate::common::response::Failure;
use crate::guild::access::Own;
use crate::guild::leveling;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        measures::CountedTab,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, number, text, texts},
    },
};
use announcements::Announcements;
use answer::{Answer, Clans};
use gains::GainsTab;
use leaderboard::Leaderboard;
use presets::Presets;
use progression::Progression;

const TEMPLATE: &str = "pages/dashboard/leveling/member_levels.html";
const PATH: &str = "/leveling";
const MODULE: &str = "leveling";
const MEMBERS: &str = "members";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Presets,
    Gains,
    Progression,
    Announcements,
    Leaderboard,
    Import,
}

impl Tab {
    /// The presets are the way in, not one of the tabs.
    const SHOWN: [(Self, &'static str, &'static str, &'static str); 5] = [
        (Self::Gains, "gains", "lv_tab_gains", "settings"),
        (
            Self::Progression,
            "progression",
            "lv_tab_progression",
            "graduation-cap",
        ),
        (
            Self::Announcements,
            "annonces",
            "lv_tab_announcements",
            "bell",
        ),
        (
            Self::Leaderboard,
            "leaderboard",
            "lv_tab_leaderboard",
            "graduation-cap",
        ),
        (Self::Import, "import", "lv_tab_import", "upload"),
    ];

    /// Any other name opens the presets: the old dashboard's links still lead
    /// somewhere.
    fn named(name: Option<&str>) -> Self {
        Self::SHOWN
            .into_iter()
            .find_map(|(tab, each, ..)| (Some(each) == name).then_some(tab))
            .unwrap_or(Self::Presets)
    }
}

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    q: Option<String>,
    page: Option<i64>,
}

/// What `pages/dashboard/leveling/member_levels.html` shows.
#[derive(Serialize)]
struct LevelsPage {
    is_off: bool,
    may_manage: bool,
    modules: String,
    /// To the detailed settings, or back to the presets.
    other_side: String,
    is_home: bool,
    /// The module is on, but its settings say otherwise.
    is_paused: bool,
    tabs: Vec<CountedTab>,
    /// One of them, the tab's; none when the bot doesn't answer.
    presets: Option<Presets>,
    gains: Option<GainsTab>,
    progression: Option<Progression>,
    announcements: Option<Announcements>,
    leaderboard: Option<Leaderboard>,
    is_import: bool,
    text: Texts,
}

pub async fn member_levels(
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
    let tab = match Tab::named(in_path.as_deref()) {
        Tab::Import if !may_manage => Tab::Presets,
        tab => tab,
    };
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let answer = if is_off {
        None
    } else {
        read_answer::<Answer>(leveling::settings::read(
            visit.engine(),
            Own(visit.member.clone()),
        ))
        .await
    };
    let is_home = tab == Tab::Presets;
    let count = answer
        .as_ref()
        .map(|answer| answer.stats.member_count)
        .filter(|count| *count > 0);
    let mut page = LevelsPage {
        is_off,
        may_manage,
        modules: link_to(id, "/modules"),
        other_side: link_to(id, if is_home { "/leveling/gains" } else { PATH }),
        is_home,
        is_paused: answer.as_ref().is_some_and(|answer| !answer.config.enabled),
        tabs: Tab::SHOWN
            .into_iter()
            .filter(|(each, ..)| *each != Tab::Import || may_manage)
            .map(|(each, name, label, icon)| CountedTab {
                label: text(label),
                icon,
                href: link_to(id, &format!("{PATH}/{name}")),
                active: each == tab,
                count: count.filter(|_| each == Tab::Leaderboard).map(number),
            })
            .collect(),
        presets: None,
        gains: None,
        progression: None,
        announcements: None,
        leaderboard: None,
        is_import: false,
        text: texts(texts::TEXTS),
    };
    if let Some(answer) = &answer {
        let config = &answer.config;
        match tab {
            Tab::Presets => page.presets = Some(presets::load(&visit, config).await),
            Tab::Gains => {
                let clans = visit.ask_bot::<Clans>("/clans").await;
                page.gains = Some(gains::load(&visit, answer, clans.as_ref()).await);
            }
            Tab::Progression => {
                page.progression = Some(progression::load(&visit, answer).await);
            }
            Tab::Announcements => {
                page.announcements = Some(announcements::load(&visit, config).await);
            }
            Tab::Leaderboard => {
                let shows_files = state.may_view(MEMBERS);
                let curve = config.curve();
                page.leaderboard = Some(
                    leaderboard::load(&visit, &answer.stats, curve, &asked, shows_files).await,
                );
            }
            Tab::Import => page.is_import = true,
        }
    }
    Ok(visit.show(TEMPLATE, &shell, "levels", &page).await)
}

/// The step of a field that holds `value`: a tenth, unless it is finer already.
fn step_of(value: f64) -> &'static str {
    let tenths = value * 10.0;
    if (tenths - tenths.round()).abs() < 1e-9 {
        "0.1"
    } else {
        "any"
    }
}
