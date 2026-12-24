//! `/dashboard/{guild_id}/leveling`: how members earn XP, what each level asks for
//! and gives, and who is the first. Each tab saves its own settings.
mod announcements;
mod answer;
mod gains;
mod import;
mod leaderboard;
mod level_curve;
mod presets;
mod progression;
mod steps;
mod texts;
mod writes;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use crate::{
    common::response::Failure,
    formulaires::leveling::{LevelSteps, LevelUpMessage, XpGains},
    guild::{access::Own, leveling},
    pages::dashboard::{
        layout::page_frame::{self, Shell},
        shared::{
            htmx_forms::is_from_htmx,
            measures::CountedTab,
            member_visit::{Visit, render_page},
            page_links::link_to,
            route_answers::read_answer,
            translated_texts::{Texts, number, text, texts},
        },
    },
};
use announcements::Announcements;
use answer::{Answer, Clans};
use gains::GainsTab;
use import::ImportTab;
use leaderboard::Leaderboard;
use presets::Presets;
use progression::Progression;
pub use writes::{
    add_reward, change_resync, create_channel, create_channel_at_start, draw_multipliers,
    read_resync, remove_reward, resume, save,
};

const TEMPLATE: &str = "pages/dashboard/leveling/member_levels.html";
/// What the tabs and the forms change, for htmx.
const PART: &str = "pages/dashboard/leveling/_member_levels_content.html";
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

    /// Empty for the presets.
    fn name(self) -> &'static str {
        let shown = Self::SHOWN.iter().find(|(tab, ..)| *tab == self);
        shown.map(|(_, name, ..)| *name).unwrap_or_default()
    }

    fn address(self, guild_id: &str) -> String {
        match self.name() {
            "" => link_to(guild_id, PATH),
            name => link_to(guild_id, &format!("{PATH}/{name}")),
        }
    }

    /// `count`: the members of the ranking.
    fn all(shown: Self, guild_id: &str, may_manage: bool, count: Option<i64>) -> Vec<CountedTab> {
        Self::SHOWN
            .into_iter()
            .filter(|(each, ..)| *each != Self::Import || may_manage)
            .map(|(each, _, label, icon)| CountedTab {
                label: text(label),
                icon,
                href: each.address(guild_id),
                active: each == shown,
                count: count
                    .filter(|count| *count > 0 && each == Self::Leaderboard)
                    .map(number),
            })
            .collect()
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

/// What `pages/dashboard/leveling/_member_levels_content.html` shows.
#[derive(Serialize)]
struct LevelsPage {
    address: String,
    /// Its name in the address; empty for the presets.
    tab: &'static str,
    api: String,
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
    /// To bring one from another bot.
    ranking: Option<ImportTab>,
    text: Texts,
}

/// What every answer of the page reads.
struct Loaded {
    shell: Shell,
    is_off: bool,
    may_manage: bool,
    /// Whether the member may open the files of the others.
    shows_files: bool,
    /// `None` when it can't be read.
    answer: Option<Answer>,
}

/// The form of a tab that was refused.
enum Refused {
    Gains(XpGains),
    Steps(LevelSteps),
    Announcement(LevelUpMessage),
}

pub async fn member_levels(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let Some(loaded) = load(&engine, &visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let tab = match tab_in(in_path) {
        Tab::Import if !loaded.may_manage => Tab::Presets,
        tab => tab,
    };
    Ok(show(&visit, request, tab, &asked, loaded, None).await)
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
        shows_files: state.may_view(MEMBERS),
        answer: if is_off { None } else { read(visit).await },
        is_off,
        shell,
    }))
}

/// The settings, the rewards and the figures.
async fn read(visit: &Visit) -> Option<Answer> {
    read_answer(leveling::settings::read(
        visit.engine(),
        Own(visit.member.clone()),
    ))
    .await
}

/// The page, or its part for htmx.
async fn show(
    visit: &Visit,
    request: Page,
    tab: Tab,
    asked: &Asked,
    loaded: Loaded,
    refused: Option<Refused>,
) -> Response {
    let id = visit.guild_id();
    let Loaded {
        shell,
        is_off,
        may_manage,
        shows_files,
        answer,
    } = loaded;
    let is_home = tab == Tab::Presets;
    let count = answer.as_ref().map(|answer| answer.stats.member_count);
    let mut page = LevelsPage {
        address: link_to(id, PATH),
        tab: tab.name(),
        api: format!("/api/dashboard/guilds/{id}/leveling"),
        is_off,
        may_manage,
        modules: link_to(id, "/modules"),
        other_side: if is_home { Tab::Gains } else { Tab::Presets }.address(id),
        is_home,
        is_paused: answer.as_ref().is_some_and(|answer| !answer.config.enabled),
        tabs: Tab::all(tab, id, may_manage, count),
        presets: None,
        gains: None,
        progression: None,
        announcements: None,
        leaderboard: None,
        ranking: None,
        text: texts(texts::TEXTS),
    };
    if let Some(answer) = &answer {
        let config = &answer.config;
        match tab {
            Tab::Presets => page.presets = Some(presets::load(visit, config, &request).await),
            Tab::Gains => {
                let clans = visit.ask_bot::<Clans>("/clans").await;
                let sent = match refused {
                    Some(Refused::Gains(form)) => Some(form),
                    _ => None,
                };
                let gains = gains::load(visit, answer, clans.as_ref(), &request, sent);
                page.gains = Some(gains.await);
            }
            Tab::Progression => {
                let sent = match refused {
                    Some(Refused::Steps(form)) => Some(form),
                    _ => None,
                };
                page.progression = Some(progression::load(visit, answer, &request, sent).await);
            }
            Tab::Announcements => {
                let sent = match refused {
                    Some(Refused::Announcement(form)) => Some(form),
                    _ => None,
                };
                page.announcements = Some(announcements::load(visit, config, &request, sent).await);
            }
            Tab::Leaderboard => {
                let curve = config.curve();
                let board = leaderboard::load(visit, &answer.stats, curve, asked, shows_files);
                page.leaderboard = Some(board.await);
            }
            Tab::Import => page.ranking = Some(ImportTab::empty(&request)),
        }
    }
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    render_page(request, template, shell, "levels", &page)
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
