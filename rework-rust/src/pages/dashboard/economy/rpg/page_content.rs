//! What the page shows of what is asked.
use chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, Config, MODULE, PART, PATH, Saved, TEMPLATE, Tab, page_texts::TEXTS};
use crate::{
    adventures::AdventuresTab, bestiary::BestiaryTab, dungeons::DungeonsTab, fishing::FishingTab,
    guilds::GuildsTab, quests::QuestsTab, raid::RaidTab, recipes::RecipesTab, titles::TitlesTab,
    tower::TowerTab,
};
use base::{common::web::response::Failure, settings::SETTINGS};
use guild_economy as economy;
use pages_core::dashboard::{
    economy::currency::Currency,
    layout::page_frame::{self, Overview},
    shared::{
        answers::route_answers::read_answer,
        discord::emojis::Emojis,
        figures::measures::PageTab,
        forms::htmx_forms::is_from_htmx,
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, text, text_with, texts},
    },
};

/// What `pages/dashboard/economy/_rpg_content.html` shows.
#[derive(Serialize)]
struct RpgPage {
    is_off: bool,
    modules: String,
    /// Of the open tab.
    address: String,
    /// The same with what is listed, once a form is closed.
    closes_to: String,
    /// Of the first tab: those of the changes start with it.
    home: String,
    may_manage: bool,
    tabs: Vec<PageTab>,
    /// What members see without the dashboard.
    public_page: String,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    /// Those the fields pick from, once for the whole page.
    emojis: Option<Emojis>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    is_paused: bool,
    currency: Currency,
    currency_icon: Option<String>,
    /// One thing at a time.
    shown: Shown,
}

/// `None` when the bot doesn't answer.
#[derive(Serialize)]
#[serde(tag = "kind", content = "content", rename_all = "snake_case")]
pub(super) enum Shown {
    Recipes(Option<Box<RecipesTab>>),
    Bestiary(Option<Box<BestiaryTab>>),
    Dungeons(Option<Box<DungeonsTab>>),
    Tower(Option<Box<TowerTab>>),
    Fishing(Option<Box<FishingTab>>),
    Raid(Option<Box<RaidTab>>),
    Quests(Option<Box<QuestsTab>>),
    Titles(Option<Box<TitlesTab>>),
    Adventures(Option<Box<AdventuresTab>>),
    Guilds(Option<Box<GuildsTab>>),
}

/// What every tab needs to be written.
pub(super) struct Known<'a> {
    pub(super) visit: &'a Visit,
    pub(super) config: &'a Config,
    pub(super) asked: &'a Asked,
    pub(super) address: &'a str,
    /// Of the first tab: those of the changes start with it.
    pub(super) home: &'a str,
    /// For what the bot works out, and for its files.
    pub(super) api: &'a str,
    pub(super) may_manage: bool,
    /// Whether the member may see the files of the others.
    pub(super) shows_files: bool,
    pub(super) zone: Tz,
}

impl Known<'_> {
    /// Where a form gets one more line; `edited`: what the form is about.
    pub(super) fn adds(&self, what: &str, edited: Option<&str>) -> String {
        let opened = edited.map_or_else(
            || "new=1".to_owned(),
            |id| format!("edit={}", urlencoding::encode(id)),
        );
        format!("{}/{what}/line?{opened}", self.home)
    }

    /// The open tab with what it lists, and the form of `edited` over it.
    pub(super) fn opens(&self, edited: &str) -> String {
        let search = self.asked.search();
        let kept = if search.is_empty() { "" } else { "&" };
        format!("{}?{search}{kept}edit={edited}", self.address)
    }

    pub(super) fn coins_label(&self) -> String {
        text_with(
            "eco_bestiary_coin_reward",
            &[("currency", &self.config.currency_name)],
        )
    }
}

/// The tab `name`, empty for the first one: the whole page, or its part for htmx.
pub(super) async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    name: &str,
    asked: Asked,
) -> Result<Response, Failure> {
    let Some(tab) = Tab::at(name) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (shell, content) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_config(visit),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let content = match content {
        None => None,
        Some(config) => {
            let shown = open(engine, visit, tab, &asked, &config, &state).await?;
            Some(Content {
                is_paused: !config.enabled,
                currency: Currency::of(
                    &config.currency_name,
                    &config.currency_emoji,
                    config.currency_icon.is_some(),
                ),
                currency_icon: config.currency_icon,
                shown,
            })
        }
    };
    let may_manage = may_manage(visit, &state);
    let is_whole = !is_from_htmx(&request.headers);
    let page = RpgPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        may_manage,
        tabs: tabs(id, tab),
        public_page: format!("{}/{id}/clan-rpg", SETTINGS.dashboard_url),
        closes_to: match asked.search() {
            search if search.is_empty() => link_to(id, tab.path()),
            search => format!("{}?{search}", link_to(id, tab.path())),
        },
        address: link_to(id, tab.path()),
        home: link_to(id, PATH),
        content,
        emojis: (is_whole && may_manage).then(|| Emojis::of(id)),
        text: texts(TEXTS),
    };
    let (template, shell) = if is_whole {
        (TEMPLATE, Some(&shell))
    } else {
        (PART, None)
    };
    Ok(render_page(request, template, shell, "rpg", &page))
}

pub(super) async fn read_config(visit: &Visit) -> Option<Config> {
    let saved = economy::game_settings::settings::read(visit.engine(), visit.member.clone());
    let Saved { config } = read_answer(saved).await?;
    Some(config)
}

pub(super) fn may_manage(visit: &Visit, state: &Overview) -> bool {
    visit.member.access.can_manage_settings() || state.may_configure(MODULE)
}

/// What `tab` holds, and what the address opens of it.
pub(super) async fn open(
    engine: &AEngine,
    visit: &Visit,
    tab: Tab,
    asked: &Asked,
    config: &Config,
    state: &Overview,
) -> Result<Shown, Failure> {
    let id = visit.guild_id();
    let known = Known {
        visit,
        config,
        asked,
        address: &link_to(id, tab.path()),
        home: &link_to(id, PATH),
        api: &format!("/api/dashboard/guilds/{id}/economy"),
        may_manage: may_manage(visit, state),
        shows_files: state.may_view("members"),
        zone: visit.timezone(engine).await?,
    };
    Ok(open_tab(tab, &known).await)
}

async fn open_tab(tab: Tab, known: &Known<'_>) -> Shown {
    match tab {
        Tab::Bestiary => Shown::Bestiary(BestiaryTab::of(known).await.map(Box::new)),
        Tab::Dungeons => Shown::Dungeons(DungeonsTab::of(known).await.map(Box::new)),
        Tab::Tower => Shown::Tower(TowerTab::of(known).await.map(Box::new)),
        Tab::Fishing => Shown::Fishing(FishingTab::of(known).await.map(Box::new)),
        Tab::Raid => Shown::Raid(RaidTab::of(known).await.map(Box::new)),
        Tab::Quests => Shown::Quests(QuestsTab::of(known).await.map(Box::new)),
        Tab::Titles => Shown::Titles(TitlesTab::of(known).await.map(Box::new)),
        Tab::Adventures => Shown::Adventures(AdventuresTab::of(known).await.map(Box::new)),
        Tab::Guilds => Shown::Guilds(GuildsTab::of(known).await.map(Box::new)),
        Tab::Recipes => Shown::Recipes(RecipesTab::of(known).await.map(Box::new)),
    }
}

pub(super) fn tabs(guild_id: &str, open: Tab) -> Vec<PageTab> {
    Tab::ALL
        .into_iter()
        .map(|tab| {
            let (label, icon) = tab.label();
            PageTab {
                label: text(label),
                icon,
                href: link_to(guild_id, tab.path()),
                active: tab == open,
            }
        })
        .collect()
}
