//! What the page shows of what is asked.
use runique::chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, Config, MODULE, PART, PATH, Saved, TEMPLATE, Tab, page_texts::TEXTS};
use crate::tabs::{Read, Shown};
use base_settings::SETTINGS;
use base_web::response::Failure;
use dashboard_frame::{
    economy::currency::Currency,
    layout::{
        page_frame::{self, Overview},
        page_module::PageModule,
    },
    visit::member_visit::{Visit, render_page},
};
use guild_economy as economy;
use tools::{
    answers::route_answers::read_answer,
    discord::emojis::Emojis,
    figures::measures::PageTab,
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

/// What `pages/dashboard/economy/_rpg_content.html` shows.
#[derive(Serialize)]
struct RpgPage<'a> {
    is_off: bool,
    module: PageModule,
    /// Of the open tab.
    address: &'a str,
    /// The same with what is listed, once a form is closed.
    closes_to: String,
    /// Of the first tab: those of the changes start with it.
    home: &'a str,
    may_manage: bool,
    tabs: Vec<PageTab>,
    /// What members see without the dashboard.
    public_page: String,
    /// `None` when the bot doesn't answer.
    content: Option<Content<'a>>,
    /// Those the fields pick from, once for the whole page.
    emojis: Option<Emojis>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Content<'a> {
    is_paused: bool,
    currency: Currency,
    currency_icon: Option<&'a str>,
    /// One thing at a time.
    shown: Shown<'a>,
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
            |id| format!("edit={}", runique::urlencoding::encode(id)),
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
    let (shell, config, zone, read) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        read_config(visit),
        visit.timezone(engine),
        Read::of(tab, visit, &asked),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let addresses = Addresses::of(id, tab);
    let content = match &config {
        None => None,
        Some(config) => {
            let known = addresses.known(visit, config, &asked, &state, zone?);
            Some(Content {
                is_paused: !config.enabled,
                currency: Currency::of(
                    &config.currency_name,
                    &config.currency_emoji,
                    config.currency_icon.is_some(),
                ),
                currency_icon: config.currency_icon.as_deref(),
                shown: read.shown(&known),
            })
        }
    };
    let may_manage = may_manage(visit, &state);
    let is_whole = !is_from_htmx(&request.headers);
    let page = RpgPage {
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
        may_manage,
        tabs: tabs(id, tab),
        public_page: format!("{}/{id}/clan-rpg", SETTINGS.dashboard_url),
        closes_to: match asked.search() {
            search if search.is_empty() => addresses.tab.clone(),
            search => format!("{}?{search}", addresses.tab),
        },
        address: &addresses.tab,
        home: &addresses.home,
        content,
        emojis: (is_whole && may_manage).then(|| Emojis::of(id)),
        text: kept_texts(TEXTS),
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(request, template, shell.as_ref(), "rpg", &page))
}

/// Where the page and its changes are.
pub(super) struct Addresses {
    tab: String,
    home: String,
    api: String,
}

impl Addresses {
    pub(super) fn of(guild_id: &str, tab: Tab) -> Self {
        Self {
            tab: link_to(guild_id, tab.path()),
            home: link_to(guild_id, PATH),
            api: format!("/api/dashboard/guilds/{guild_id}/economy"),
        }
    }

    pub(super) fn known<'a>(
        &'a self,
        visit: &'a Visit,
        config: &'a Config,
        asked: &'a Asked,
        state: &Overview,
        zone: Tz,
    ) -> Known<'a> {
        Known {
            visit,
            config,
            asked,
            address: &self.tab,
            home: &self.home,
            api: &self.api,
            may_manage: may_manage(visit, state),
            shows_files: state.may_view("members"),
            zone,
        }
    }
}

pub(super) async fn read_config(visit: &Visit) -> Option<Config> {
    let saved = economy::game_settings::settings::read(visit.engine(), visit.member.clone());
    let Saved { config } = read_answer(saved).await?;
    Some(config)
}

pub(super) fn may_manage(visit: &Visit, state: &Overview) -> bool {
    visit.member.access.can_manage_settings() || state.may_configure(MODULE)
}

fn tabs(guild_id: &str, open: Tab) -> Vec<PageTab> {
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
