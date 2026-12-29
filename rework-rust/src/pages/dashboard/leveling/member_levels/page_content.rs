//! What the page shows of what is asked.
use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, MEMBERS, MODULE, PART, PATH, TEMPLATE, Tab, texts::TEXTS};
use crate::{
    answer::{Answer, Clans},
    tab_pages::{
        announcements::{self, Announcements},
        gains::{self, GainsTab},
        import::ImportTab,
        leaderboard::{self, Leaderboard},
        presets::{self, Presets},
        progression::{self, Progression},
    },
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{
        page_frame::{self, Shell},
        page_module::PageModule,
    },
    visit::{
        member_visit::{Visit, render_page},
        server_clock::clock_of,
    },
};
use guild_core::access::Own;
use guild_leveling::{
    self as leveling,
    formulaires::{LevelSteps, LevelUpMessage, XpGains},
};
use page_clans::read_overview;
use tools::{
    answers::route_answers::read_answer,
    figures::measures::CountedTab,
    page::page_links::link_to,
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

/// What `pages/dashboard/leveling/_member_levels_content.html` shows.
#[derive(Serialize)]
struct LevelsPage {
    address: String,
    /// Its name in the address; empty for the presets.
    tab: &'static str,
    api: String,
    is_off: bool,
    may_manage: bool,
    module: PageModule,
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
    text: &'static Texts,
}

/// What every answer of the page reads.
pub(super) struct Loaded {
    /// `None` for a part, which htmx asks for.
    pub(super) shell: Option<Shell>,
    pub(super) is_off: bool,
    pub(super) module: PageModule,
    pub(super) may_manage: bool,
    /// Whether the member may open the files of the others.
    pub(super) shows_files: bool,
    /// `None` when it can't be read.
    pub(super) answer: Option<Answer>,
}

/// The form of a tab that was refused.
pub(super) enum Refused {
    Gains(XpGains),
    Steps(LevelSteps),
    Announcement(LevelUpMessage),
}

/// `None` for a server the database doesn't know.
pub(super) async fn load(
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
        shows_files: state.may_view(MEMBERS),
        answer: if is_off { None } else { read(visit).await },
        module: PageModule::of(&state, visit.guild_id(), MODULE, PATH),
        is_off,
        shell,
    }))
}

/// The settings, the rewards and the figures.
pub(super) async fn read(visit: &Visit) -> Option<Answer> {
    read_answer(leveling::settings::read(
        visit.engine(),
        Own(visit.member.clone()),
    ))
    .await
}

/// The page, or its part for htmx.
pub(super) async fn show(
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
        module,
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
        module,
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
        text: kept_texts(TEXTS),
    };
    if let Some(answer) = &answer {
        let config = &answer.config;
        match tab {
            Tab::Presets => page.presets = Some(presets::load(visit, config, &request).await),
            Tab::Gains => {
                let clans = read_overview::<Clans>(visit).await;
                let clock = match clock_of(&visit.engine(), visit).await {
                    Ok(clock) => clock,
                    Err(failure) => return failure.into_response(),
                };
                let sent = match refused {
                    Some(Refused::Gains(form)) => Some(form),
                    _ => None,
                };
                let gains = gains::load(visit, answer, clans.as_ref(), &request, sent, clock);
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
    let template = if shell.is_some() { TEMPLATE } else { PART };
    render_page(request, template, shell.as_ref(), "levels", &page)
}
