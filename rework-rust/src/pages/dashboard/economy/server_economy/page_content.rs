//! What the page shows of what is asked.
use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, MODULE, PART, PATH, TEMPLATE, Tab, answer, page_texts::TEXTS};
use crate::{
    answer::Config, black_market::BlackMarket, items::ItemsTab, players::PlayersTab,
    settings::Settings, shop::ShopTab,
};
use base::common::web::response::Failure;
use guild_economy as economy;
use pages_core::dashboard::{
    economy::{currency::Currency, game_items::Items},
    layout::page_frame,
    shared::{
        answers::route_answers::read_answer,
        discord::emojis::Emojis,
        figures::measures::PageTab,
        forms::{form_choices, htmx_forms::is_from_htmx},
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, text, texts},
    },
};

/// What `pages/dashboard/economy/server_economy.html` shows.
#[derive(Serialize)]
struct EconomyPage {
    is_off: bool,
    modules: String,
    quick_setup: String,
    /// Of the open tab.
    address: String,
    /// Of the page, under which its forms are sent.
    home: String,
    may_manage: bool,
    tabs: Vec<PageTab>,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    /// For the whole page only: its panel stays when a tab changes.
    emojis: Option<Emojis>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    config: Config,
    currency: Currency,
    /// One thing at a time.
    shown: Shown,
}

#[derive(Serialize)]
#[serde(tag = "kind", content = "content", rename_all = "snake_case")]
enum Shown {
    Settings(Box<Settings>),
    Items(Box<ItemsTab>),
    /// `None` when the bot doesn't answer, or refuses.
    Shop(Option<Box<ShopTab>>),
    BlackMarket(Box<BlackMarket>),
    Players(Box<PlayersTab>),
}

/// What every tab needs to be written.
pub(super) struct Known<'a> {
    pub(super) visit: &'a Visit,
    pub(super) config: &'a Config,
    pub(super) asked: &'a Asked,
    pub(super) address: &'a str,
    pub(super) home: &'a str,
    pub(super) may_manage: bool,
}

impl Known<'_> {
    /// The address of the open tab with what it lists, and `opens`: `edit=…`, or nothing.
    pub(super) fn listing(&self, opens: &str) -> String {
        let search = self.asked.search();
        let search = [search.as_str(), opens];
        let search: Vec<_> = search.into_iter().filter(|part| !part.is_empty()).collect();
        if search.is_empty() {
            self.address.to_owned()
        } else {
            format!("{}?{}", self.address, search.join("&"))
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
    let (shell, config) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<answer::Saved>(economy::game_settings::settings::read(
            visit.engine(),
            visit.member.clone()
        )),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let address = link_to(id, tab.path());
    let home = link_to(id, PATH);
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let content = match config {
        None => None,
        Some(answer::Saved { config }) => {
            let known = Known {
                visit,
                config: &config,
                asked: &asked,
                address: &address,
                home: &home,
                may_manage,
            };
            let shown = match tab {
                Tab::Settings => Shown::Settings(Box::new(Settings::of(&known).await)),
                Tab::Items => {
                    let items = read_answer::<Items>(economy::objects::items::read(
                        visit.engine(),
                        visit.member.clone(),
                    ))
                    .await;
                    Shown::Items(Box::new(ItemsTab::of(&known, items)))
                }
                Tab::Shop => {
                    let zone = visit.timezone(engine).await?;
                    Shown::Shop(ShopTab::of(&known, zone).await.map(Box::new))
                }
                Tab::BlackMarket => {
                    let (channels, roles) = tokio::join!(
                        form_choices::writable_channels(visit),
                        form_choices::roles(visit),
                    );
                    Shown::BlackMarket(Box::new(BlackMarket::of(
                        &config,
                        channels.unwrap_or_default(),
                        roles.unwrap_or_default(),
                    )))
                }
                Tab::Players => {
                    let shows_files = state.may_view("members");
                    Shown::Players(Box::new(PlayersTab::of(&known, shows_files).await))
                }
            };
            Some(Content {
                currency: Currency::of(
                    &config.currency_name,
                    &config.currency_emoji,
                    config.currency_icon.is_some(),
                ),
                config,
                shown,
            })
        }
    };
    let is_whole = !is_from_htmx(&request.headers);
    let page = EconomyPage {
        emojis: (is_whole && may_manage).then(|| Emojis::of(id)),
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        quick_setup: link_to(id, "/economy-setup"),
        may_manage,
        tabs: tabs(id, tab),
        address,
        home,
        content,
        text: texts(TEXTS),
    };
    let (template, shell) = if is_whole {
        (TEMPLATE, Some(&shell))
    } else {
        (PART, None)
    };
    Ok(render_page(request, template, shell, "economy", &page))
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
