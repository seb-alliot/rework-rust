//! `/dashboard/{guild_id}/lotteries`: members get tickets, the bot draws the
//! winners. The address holds the tab (`?tab=history`, `?tab=overview`), the
//! form (`?new=1`, `?copy={id}`, `?edit={id}`) and the sales of a lottery
//! (`?stats={id}`), with the member looked for in them (`&member=`).
pub(in crate::pages) mod answer;
mod cards;
mod form;
pub(in crate::pages) mod labels;
pub mod lines;
mod overview;
mod sales;
pub mod writes;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use crate::common::response::Failure;
use crate::guild::lotteries::{self as lottery_routes, listing};
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        assignable_roles::AssignableRoles,
        emojis::Emojis,
        form_choices,
        htmx_forms::is_from_htmx,
        measures::PageTab,
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, number, text, text_with, texts},
    },
};
use crate::settings::SETTINGS;
use answer::{Answer, Lottery, Status};
use cards::{Card, Past, Reader};
use form::{Form, Known, Start};
use labels::Labels;
use overview::{Overview, Totals};
use sales::{SalesPage, SalesReader};

const TEMPLATE: &str = "pages/dashboard/economy/lotteries.html";
/// What the tabs and the buttons change, for htmx.
const PART: &str = "pages/dashboard/economy/_lotteries_content.html";
const PATH: &str = "/lotteries";
const MODULE: &str = "lottery";

const TEXTS: &[&str] = &[
    "common_cancel",
    "common_close",
    "discord_events_blocked_desc",
    "discord_events_blocked_title",
    "lot_appearance_desc",
    "lot_btn_accept",
    "lot_btn_cancel",
    "lot_btn_delete",
    "lot_btn_draw",
    "lot_btn_duplicate",
    "lot_btn_edit",
    "lot_btn_mark_delivered",
    "lot_btn_new",
    "lot_btn_publish",
    "lot_btn_reject",
    "lot_btn_reroll",
    "lot_btn_retry_prizes",
    "lot_btn_stats",
    "lot_btn_view_discord",
    "lot_channel_hint",
    "lot_channel_pick",
    "lot_custom_ph",
    "lot_description_hint",
    "lot_editor_explainer",
    "lot_editor_locked",
    "lot_empty_desc",
    "lot_empty_title",
    "lot_ends_at_hint",
    "lot_field_button_emoji",
    "lot_field_button_label",
    "lot_field_button_style",
    "lot_field_channel",
    "lot_field_coins",
    "lot_field_custom_label",
    "lot_field_description",
    "lot_field_ends_at",
    "lot_field_image_url",
    "lot_field_item",
    "lot_field_max_tickets",
    "lot_field_max_total",
    "lot_field_payment",
    "lot_field_quantity",
    "lot_field_request_channel",
    "lot_field_required_roles",
    "lot_field_role",
    "lot_field_ticket_label",
    "lot_field_tickets",
    "lot_field_title",
    "lot_field_wheel",
    "lot_history_collapse",
    "lot_history_empty_desc",
    "lot_history_empty_title",
    "lot_image_url_hint",
    "lot_item_pick",
    "lot_load_error",
    "lot_look_title",
    "lot_max_tickets_hint",
    "lot_max_total_hint",
    "lot_max_total_ph",
    "lot_member_heading",
    "lot_member_label",
    "lot_member_placeholder",
    "lot_member_refunded",
    "lot_mine_button_default",
    "lot_mine_button_heading",
    "lot_no_winner",
    "lot_offer_add",
    "lot_offers_desc",
    "lot_offers_heading",
    "lot_offers_none",
    "lot_overview_empty_desc",
    "lot_overview_empty_title",
    "lot_overview_error",
    "lot_overview_lotteries",
    "lot_overview_regulars_heading",
    "lot_overview_trend_heading",
    "lot_page_desc",
    "lot_page_title",
    "lot_preview_heading",
    "lot_prize_add",
    "lot_prizes_desc",
    "lot_prizes_heading",
    "lot_prizes_none",
    "lot_public_copied",
    "lot_public_copy",
    "lot_public_line",
    "lot_public_view",
    "lot_quick_durations",
    "lot_request_channel_hint",
    "lot_request_channel_none",
    "lot_requests_desc",
    "lot_required_roles_hint",
    "lot_required_roles_ph",
    "lot_retry",
    "lot_role_pick",
    "lot_stat_participants",
    "lot_stat_prizes",
    "lot_stat_tickets",
    "lot_stats_buyers_heading",
    "lot_stats_empty",
    "lot_stats_error",
    "lot_stats_items_heading",
    "lot_stats_offers_heading",
    "lot_stats_purchases",
    "lot_stats_title",
    "lot_status_panel_title",
    "lot_tabs_label",
    "lot_ticket_label_ph",
    "lot_title_ph",
    "lot_wheel_hint",
    "lot_winners_heading",
    "member_search_clear",
    "member_search_left_badge",
    "member_search_loading",
    "member_search_no_results",
    "member_search_prompt",
    "mp_module_off_title",
    "nav_modules",
    "reaction_roles_embed_color_reset",
];

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Tab {
    #[default]
    Current,
    History,
    /// For who runs the server: it says what each member played.
    Overview,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    #[serde(default)]
    tab: Tab,
    new: Option<String>,
    copy: Option<String>,
    edit: Option<String>,
    stats: Option<String>,
    member: Option<String>,
}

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
struct Fact {
    label: String,
    value: String,
    /// The first lottery where something waits.
    waits: Option<Link>,
}

#[derive(Serialize)]
struct Link {
    label: String,
    href: String,
}

pub async fn lotteries(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked).await
}

/// What `asked` opens: the whole page, or its part for htmx.
async fn show(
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

impl Tab {
    /// What its address asks, without the `?`.
    fn asks(self) -> &'static str {
        match self {
            Self::Current => "",
            Self::History => "tab=history",
            Self::Overview => "tab=overview",
        }
    }

    fn address(self, page: &str) -> String {
        match self.asks() {
            "" => page.to_owned(),
            asks => format!("{page}?{asks}"),
        }
    }
}

/// What the address opens over the list, once checked.
enum Window<'a> {
    Form(Start<'a>),
    Sales(&'a Lottery),
}

impl Asked {
    fn tab_for(&self, may_manage: bool) -> Tab {
        match self.tab {
            Tab::Overview if !may_manage => Tab::Current,
            tab => tab,
        }
    }

    /// The same tab, without its window.
    fn closed(self) -> Self {
        Self {
            tab: self.tab,
            ..Self::default()
        }
    }

    /// A lottery that is gone, or closed to the member, opens nothing.
    fn window<'a>(&self, answer: &'a Answer, may_manage: bool) -> Option<Window<'a>> {
        if !may_manage {
            return None;
        }
        let find = |id: &Option<String>| {
            let id = id.as_deref()?;
            answer.lotteries.iter().find(|lottery| lottery.id == id)
        };
        if let Some(lottery) = find(&self.edit).filter(|lottery| !lottery.is_over()) {
            Some(Window::Form(Start::Edit(lottery)))
        } else if let Some(lottery) = find(&self.copy) {
            Some(Window::Form(Start::Copy(lottery)))
        } else if self.new.is_some() {
            Some(Window::Form(Start::Blank))
        } else {
            let sold = find(&self.stats).filter(|lottery| lottery.status != Status::Draft);
            sold.map(Window::Sales)
        }
    }
}

impl Answer {
    /// The open ones, the next draw first, then the drafts.
    fn current(&self) -> Vec<&Lottery> {
        let mut current: Vec<_> = self
            .lotteries
            .iter()
            .filter(|lottery| !lottery.is_over())
            .collect();
        current.sort_by_key(|lottery| match lottery.status {
            Status::Open => (0, lottery.ends_at.timestamp()),
            _ => (1, 0),
        });
        current
    }
}

/// Where the list shows `lottery`.
fn place_of(lottery: &Lottery, address: &str) -> String {
    let list = if lottery.is_over() {
        Tab::History.address(address)
    } else {
        address.to_owned()
    };
    format!("{list}#lottery-{}", lottery.id)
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

fn facts(answer: &Answer, address: &str) -> Vec<Fact> {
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
