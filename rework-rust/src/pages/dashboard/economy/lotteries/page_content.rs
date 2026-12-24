//! What the page shows of what is asked.
use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, MODULE, PART, PATH, TEMPLATE, Tab, Window, page_texts::TEXTS, place_of};
use crate::{
    answer::{Answer, Lottery, Status},
    cards::{Card, Past, Reader},
    form::{Form, Known},
    labels::Labels,
    overview::{Overview, Totals},
    sales::{SalesPage, SalesReader},
};
use base::{common::web::response::Failure, settings::SETTINGS};
use guild_lotteries::{self as lottery_routes, listing};
use pages_core::dashboard::{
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
        people::assignable_roles::AssignableRoles,
        writing::translated_texts::{Texts, number, text, text_with, texts},
    },
};

/// What `pages/dashboard/economy/lotteries.html` shows.
#[derive(Serialize)]
struct LotteriesPage {
    is_off: bool,
    modules: String,
    /// Of the page, under which its forms are sent.
    address: String,
    /// Of the tab shown, before `new=1`, `edit={id}`…
    opens: String,
    /// The same, once its window is closed.
    closes_to: String,
    may_manage: bool,
    /// The same lotteries, for whoever has the link.
    public_address: String,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    /// For the whole page only: its panel stays when a form opens.
    emojis: Option<Emojis>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    tabs: Vec<PageTab>,
    facts: Vec<Fact>,
    can_create_events: Option<bool>,
    shown: Shown,
    /// The window over the list, one at a time.
    form: Option<Box<Form>>,
    sales: Option<Box<SalesPage>>,
}

#[derive(Serialize)]
#[serde(tag = "kind", content = "content", rename_all = "lowercase")]
enum Shown {
    Current(Vec<Card>),
    History(Vec<Past>),
    /// `None` when the bot doesn't answer.
    Overview(Option<Box<Overview>>),
}

/// A line of the panel on the side.
#[derive(Serialize)]
pub(super) struct Fact {
    pub(super) label: String,
    pub(super) value: String,
    /// The first lottery where something waits.
    pub(super) waits: Option<Link>,
}

#[derive(Serialize)]
pub(super) struct Link {
    label: String,
    href: String,
}

/// What `asked` opens: the whole page, or its part for htmx.
pub(super) async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: Asked,
) -> Result<Response, Failure> {
    let (shell, answer, channels, roles, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Answer>(listing::read(visit.engine(), visit.member.clone())),
        form_choices::writable_channels(visit),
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
    let content = match answer {
        None => None,
        Some(mut answer) => {
            let roles = roles.given_by(answer.bot_role_access.take());
            let reader = Reader {
                labels: Labels::of(&answer, &roles),
                channels: &channels,
                economy_is_on: answer.economy_enabled,
                rpg_is_on: answer.rpg_enabled,
                zone,
            };
            let mut form = None;
            let mut sales = None;
            match asked.window(&answer, may_manage) {
                Some(Window::Form(start)) => {
                    form = Some(Box::new(Form::of(
                        start,
                        Known {
                            answer: &answer,
                            labels: &reader.labels,
                            channels: channels.clone(),
                            roles: form_choices::roles(visit).await.unwrap_or_default(),
                            address: &address,
                            guild_id: visit.guild_id(),
                            zone,
                        },
                    )));
                }
                Some(Window::Sales(lottery)) => {
                    let reader = SalesReader {
                        visit,
                        labels: &reader.labels,
                        lottery,
                        zone,
                    };
                    sales = Some(Box::new(reader.page(asked.member.as_deref()).await));
                }
                None => {}
            }
            let shown = match tab {
                Tab::Overview => {
                    let totals = read_answer::<Totals>(lottery_routes::overview::read(
                        visit.engine(),
                        visit.member.clone(),
                    ))
                    .await;
                    Shown::Overview(
                        totals.map(|totals| Box::new(Overview::of(totals, &reader.labels, &zone))),
                    )
                }
                Tab::History => {
                    let past = answer.lotteries.iter().filter(|lottery| lottery.is_over());
                    Shown::History(past.map(|lottery| reader.past(lottery)).collect())
                }
                Tab::Current => {
                    let current = answer.current().into_iter();
                    Shown::Current(current.map(|lottery| reader.card(lottery)).collect())
                }
            };
            Some(Content {
                tabs: tabs(&answer, tab, &address, may_manage),
                facts: facts(&answer, &address),
                can_create_events: answer.can_create_events,
                shown,
                form,
                sales,
            })
        }
    };
    let is_whole = !is_from_htmx(&request.headers);
    let list = tab.address(&address);
    let page = LotteriesPage {
        is_off: state.is_off(MODULE),
        modules: link_to(visit.guild_id(), "/modules"),
        public_address: format!("{}/{}{PATH}", SETTINGS.dashboard_url, visit.guild_id()),
        address,
        opens: format!("{list}{}", if list.contains('?') { '&' } else { '?' }),
        closes_to: list,
        emojis: (is_whole && may_manage).then(|| Emojis::of(visit.guild_id())),
        may_manage,
        content,
        text: texts(TEXTS),
    };
    let (template, shell) = if is_whole {
        (TEMPLATE, Some(&shell))
    } else {
        (PART, None)
    };
    Ok(render_page(request, template, shell, "lotteries", &page))
}

fn tabs(answer: &Answer, open: Tab, address: &str, may_manage: bool) -> Vec<PageTab> {
    let over = answer
        .lotteries
        .iter()
        .filter(|lottery| lottery.is_over())
        .count();
    let counted = |name, count: usize| match count {
        0 => text(name),
        count => format!("{} ({count})", text(name)),
    };
    let mut tabs = vec![
        PageTab {
            label: counted("lot_tab_current", answer.lotteries.len() - over),
            icon: "ticket",
            href: address.to_owned(),
            active: open == Tab::Current,
        },
        PageTab {
            label: counted("lot_tab_history", over),
            icon: "clock",
            href: Tab::History.address(address),
            active: open == Tab::History,
        },
    ];
    if may_manage {
        tabs.push(PageTab {
            label: text("lot_tab_overview"),
            icon: "bar-chart-3",
            href: Tab::Overview.address(address),
            active: open == Tab::Overview,
        });
    }
    tabs
}

pub(super) fn facts(answer: &Answer, address: &str) -> Vec<Fact> {
    let with = |status| {
        answer
            .lotteries
            .iter()
            .filter(move |lottery| lottery.status == status)
    };
    let fact = |name: &str, value: String| Fact {
        label: text(name),
        value,
        waits: None,
    };
    let waiting = |name: &str, jump: &str, count: fn(&Lottery) -> usize| {
        let total: usize = answer.lotteries.iter().map(count).sum();
        let first = answer.lotteries.iter().find(|lottery| count(lottery) > 0);
        let total = total.to_string();
        Fact {
            waits: first.map(|lottery| Link {
                label: text_with(jump, &[("count", &total)]),
                href: place_of(lottery, address),
            }),
            ..fact(name, total)
        }
    };
    vec![
        fact(
            "lot_status_panel_open",
            with(Status::Open).count().to_string(),
        ),
        fact(
            "lot_status_panel_drafts",
            with(Status::Draft).count().to_string(),
        ),
        fact(
            "lot_status_panel_tickets",
            number(with(Status::Open).map(|lottery| lottery.ticket_count).sum()),
        ),
        waiting(
            "lot_status_panel_requests",
            "lot_status_panel_requests_jump",
            |lottery| lottery.requests.len(),
        ),
        waiting(
            "lot_status_panel_awaiting",
            "lot_status_panel_awaiting_jump",
            Lottery::prizes_to_give,
        ),
    ]
}
