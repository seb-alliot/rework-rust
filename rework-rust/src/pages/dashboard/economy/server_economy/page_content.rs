//! What the page shows of what is asked.
use std::mem::take;

use runique::chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, MODULE, PART, PATH, TEMPLATE, Tab, page_texts::TEXTS};
use crate::{
    answer::{Config, Saved},
    black_market::BlackMarket,
    items::ItemsTab,
    players::{self, PlayersTab},
    settings::{self, Settings},
    shop::{self, ShopTab},
};
use base_web::response::Failure;
use dashboard_frame::{
    economy::{currency::Currency, game_items::Items},
    layout::{page_frame, page_module::PageModule},
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use guild_economy as economy;
use tools::{
    answers::route_answers::read_answer,
    discord::emojis::Emojis,
    figures::measures::PageTab,
    forms::{form_choices::Choice, htmx_forms::is_from_htmx},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

/// What `pages/dashboard/economy/server_economy.html` shows.
#[derive(Serialize)]
struct EconomyPage<'a> {
    is_off: bool,
    module: PageModule,
    quick_setup: String,
    /// Of the open tab.
    address: &'a str,
    /// Of the page, under which its forms are sent.
    home: &'a str,
    may_manage: bool,
    tabs: Vec<PageTab>,
    /// `None` when the bot doesn't answer.
    content: Option<Content<'a>>,
    /// For the whole page only: its panel stays when a tab changes.
    emojis: Option<Emojis>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Content<'a> {
    config: &'a Config,
    currency: Currency,
    /// One thing at a time.
    shown: Shown<'a>,
}

#[derive(Serialize)]
#[serde(tag = "kind", content = "content", rename_all = "snake_case")]
enum Shown<'a> {
    Settings(Box<Settings<'a>>),
    Items(Box<ItemsTab<'a>>),
    /// `None` when the bot doesn't answer, or refuses.
    Shop(Option<Box<ShopTab<'a>>>),
    BlackMarket(Box<BlackMarket>),
    Players(Box<PlayersTab<'a>>),
}

/// What every tab needs to be written.
pub(super) struct Known<'a> {
    pub(super) visit: &'a Visit,
    pub(super) config: &'a Config,
    pub(super) asked: &'a Asked,
    pub(super) address: &'a str,
    pub(super) home: &'a str,
    pub(super) may_manage: bool,
    pub(super) may_see_members: bool,
}

impl Known<'_> {
    /// The address of the open tab with what it lists, and `opens`: `edit=…`, or nothing.
    pub(super) fn listing(&self, opens: &str) -> String {
        let search = self.asked.search();
        match (search.as_str(), opens) {
            ("", "") => self.address.to_owned(),
            ("", asked) | (asked, "") => format!("{}?{asked}", self.address),
            (search, opens) => format!("{}?{search}&{opens}", self.address),
        }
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
    let (shell, saved, read) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        read_answer::<Saved>(economy::game_settings::settings::read(
            visit.engine(),
            visit.member.clone()
        )),
        Read::of(engine, visit, tab, &asked),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let mut read = saved.is_some().then_some(read).transpose()?;
    let id = visit.guild_id();
    let address = link_to(id, tab.path());
    let home = link_to(id, PATH);
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let content = saved.as_ref().zip(read.as_mut()).map(|(saved, read)| {
        let known = Known {
            visit,
            config: &saved.config,
            asked: &asked,
            address: &address,
            home: &home,
            may_manage,
            may_see_members: state.may_view("members"),
        };
        Content::of(&known, read)
    });
    let is_whole = !is_from_htmx(&request.headers);
    let page = EconomyPage {
        emojis: (is_whole && may_manage).then(|| Emojis::of(id)),
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
        quick_setup: link_to(id, "/economy-setup"),
        may_manage,
        tabs: tabs(id, tab),
        address: &address,
        home: &home,
        content,
        text: kept_texts(TEXTS),
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "economy",
        &page,
    ))
}

/// What the open tab reads, beside the settings all of them show.
enum Read {
    Settings(settings::Read),
    Items(Option<Items>),
    Shop(Option<Box<shop::Answer>>, Tz),
    BlackMarket {
        channels: Vec<Choice>,
        roles: Vec<Choice>,
    },
    Players(players::Read),
}

impl Read {
    async fn of(engine: &AEngine, visit: &Visit, tab: Tab, asked: &Asked) -> Result<Self, DbErr> {
        Ok(match tab {
            Tab::Settings => Self::Settings(settings::Read::of(visit).await),
            Tab::Items => Self::Items(
                read_answer(economy::objects::items::read(
                    visit.engine(),
                    visit.member.clone(),
                ))
                .await,
            ),
            Tab::Shop => {
                let (answer, zone) = tokio::join!(shop::read(visit), visit.timezone(engine));
                Self::Shop(answer.map(Box::new), zone?)
            }
            Tab::BlackMarket => {
                let (channels, roles) = tokio::join!(
                    server_choices::writable_channels(visit),
                    server_choices::roles(visit),
                );
                Self::BlackMarket {
                    channels: channels.unwrap_or_default(),
                    roles: roles.unwrap_or_default(),
                }
            }
            Tab::Players => Self::Players(players::Read::of(visit, asked).await),
        })
    }
}

impl<'a> Content<'a> {
    fn of(known: &Known<'a>, read: &'a mut Read) -> Self {
        let config = known.config;
        Self {
            currency: Currency::of(
                &config.currency_name,
                &config.currency_emoji,
                config.currency_icon.is_some(),
            ),
            config,
            shown: match read {
                Read::Settings(read) => Shown::Settings(Box::new(Settings::of(known, read))),
                Read::Items(items) => {
                    let items = items.as_ref().map(|answer| answer.items.as_slice());
                    Shown::Items(Box::new(ItemsTab::of(known, items)))
                }
                Read::Shop(answer, zone) => Shown::Shop(
                    answer
                        .as_deref()
                        .map(|answer| Box::new(ShopTab::of(known, answer, *zone))),
                ),
                Read::BlackMarket { channels, roles } => Shown::BlackMarket(Box::new(
                    BlackMarket::of(config, take(channels), take(roles)),
                )),
                Read::Players(read) => Shown::Players(Box::new(PlayersTab::of(known, read))),
            },
        }
    }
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

/// What the fields of the emoji picker need.
pub(super) fn emojis(known: &Known) -> Option<Emojis> {
    known.may_manage.then(|| Emojis::of(known.visit.guild_id()))
}
