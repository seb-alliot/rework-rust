//! What the page shows of what is asked.
use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, MODULE, PART, PATH, TEMPLATE, Tab, Window, page_texts::TEXTS};
use crate::{
    answer::Answer,
    cards::{Card, Past, Reader},
    form::{Form, Known},
    labels::Labels,
    overview::{Overview, Totals},
    sales::{SalesPage, SalesReader},
    tabs_and_facts::{Fact, facts, tabs},
};
use base_settings::SETTINGS;
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    people::assignable_roles::AssignableRoles,
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use guild_lotteries::{self as lottery_routes, listing};
use tools::{
    answers::route_answers::read_answer,
    discord::emojis::Emojis,
    figures::measures::PageTab,
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::translated_texts::{Texts, texts},
};

/// What `pages/dashboard/economy/lotteries.html` shows.
#[derive(Serialize)]
struct LotteriesPage<'a> {
    is_off: bool,
    module: PageModule,
    /// Of the page, under which its forms are sent.
    address: &'a str,
    /// Of the tab shown, before `new=1`, `edit={id}`…
    opens: String,
    /// The same, once its window is closed.
    closes_to: String,
    may_manage: bool,
    /// The same lotteries, for whoever has the link.
    public_address: String,
    /// `None` when the bot doesn't answer.
    content: Option<Content<'a>>,
    /// For the whole page only: its panel stays when a form opens.
    emojis: Option<Emojis>,
    text: Texts,
}

#[derive(Serialize)]
struct Content<'a> {
    tabs: Vec<PageTab>,
    facts: [Fact; 5],
    can_create_events: Option<bool>,
    shown: Shown<'a>,
    /// The window over the list, one at a time.
    #[serde(flatten)]
    opened: Opened<'a>,
}

#[derive(Default, Serialize)]
struct Opened<'a> {
    form: Option<Box<Form<'a>>>,
    sales: Option<Box<SalesPage<'a>>>,
}

#[derive(Serialize)]
#[serde(tag = "kind", content = "content", rename_all = "lowercase")]
enum Shown<'a> {
    Current(Vec<Card<'a>>),
    History(Vec<Past<'a>>),
    /// `None` when the bot doesn't answer.
    Overview(Option<Box<Overview>>),
}

/// What `asked` opens: the whole page, or its part for htmx.
pub(super) async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
) -> Result<Response, Failure> {
    let (shell, answer, channels, roles, zone) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        read_answer::<Answer>(listing::read(visit.engine(), visit.member.clone())),
        server_choices::writable_channels(visit),
        AssignableRoles::ask(visit),
        visit.timezone(engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    // The bot refuses the others, whatever they may do with the module.
    let may_manage = visit.member.access.can_manage_settings();
    let address = link_to(visit.guild_id(), PATH);
    let tab = asked.tab_for(may_manage);
    let channels = channels.unwrap_or_default();
    let read = answer.map(|mut answer| {
        let roles = roles.given_by(answer.bot_role_access.take());
        (answer, roles)
    });
    let reader = read.as_ref().map(|(answer, roles)| Reader {
        labels: Labels::of(answer, roles),
        channels: &channels,
        economy_is_on: answer.economy_enabled,
        rpg_is_on: answer.rpg_enabled,
        zone,
    });
    let content = match read.as_ref().zip(reader.as_ref()) {
        Some(((answer, _), reader)) => {
            let window = asked.window(answer, may_manage);
            let (opened, shown) = tokio::join!(
                Opened::read(
                    visit,
                    answer,
                    reader,
                    window,
                    asked.member.as_deref(),
                    &address
                ),
                Shown::read(visit, answer, reader, tab),
            );
            Some(Content {
                tabs: tabs(answer, tab, &address, may_manage),
                facts: facts(answer, &address),
                can_create_events: answer.can_create_events,
                shown,
                opened,
            })
        }
        None => None,
    };
    let is_whole = !is_from_htmx(&request.headers);
    let list = tab.address(&address);
    let page = LotteriesPage {
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, visit.guild_id(), MODULE, PATH),
        public_address: format!("{}/{}{PATH}", SETTINGS.dashboard_url, visit.guild_id()),
        address: &address,
        opens: format!("{list}{}", if list.contains('?') { '&' } else { '?' }),
        closes_to: list,
        emojis: (is_whole && may_manage).then(|| Emojis::of(visit.guild_id())),
        may_manage,
        content,
        text: texts(TEXTS),
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "lotteries",
        &page,
    ))
}

impl<'a> Opened<'a> {
    /// `member`: looked for in the sales. `address`: of the page.
    async fn read(
        visit: &'a Visit,
        answer: &'a Answer,
        reader: &'a Reader<'a>,
        window: Option<Window<'a>>,
        member: Option<&str>,
        address: &'a str,
    ) -> Self {
        match window {
            Some(Window::Form(start)) => {
                let known = Known {
                    answer,
                    labels: &reader.labels,
                    channels: reader.channels,
                    roles: server_choices::roles(visit).await.unwrap_or_default(),
                    address,
                    guild_id: visit.guild_id(),
                    zone: reader.zone,
                };
                Self {
                    form: Some(Box::new(Form::of(start, known))),
                    sales: None,
                }
            }
            Some(Window::Sales(lottery)) => {
                let sales = SalesReader {
                    visit,
                    labels: &reader.labels,
                    lottery,
                    zone: reader.zone,
                };
                Self {
                    form: None,
                    sales: Some(Box::new(sales.page(member).await)),
                }
            }
            None => Self::default(),
        }
    }
}

impl<'a> Shown<'a> {
    async fn read(visit: &Visit, answer: &'a Answer, reader: &Reader<'_>, tab: Tab) -> Self {
        match tab {
            Tab::Overview => {
                let totals = lottery_routes::overview::read(visit.engine(), visit.member.clone());
                let totals = read_answer::<Totals>(totals).await;
                let overview = |totals| Overview::of(totals, &reader.labels, &reader.zone);
                Self::Overview(totals.map(|totals| Box::new(overview(totals))))
            }
            Tab::History => {
                let past = answer.lotteries.iter().filter(|lottery| lottery.is_over());
                Self::History(past.map(|lottery| reader.past(lottery)).collect())
            }
            Tab::Current => {
                let current = answer.current().into_iter();
                Self::Current(current.map(|lottery| reader.card(lottery)).collect())
            }
        }
    }
}
