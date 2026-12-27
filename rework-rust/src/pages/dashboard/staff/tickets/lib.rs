//! `/dashboard/{guild_id}/tickets/{tab}`: the inbox, how the support does, what
//! the members think of it, its prepared answers, who may not open a ticket and
//! the transcripts, and the settings.
mod blacklist;
mod inbox;
mod lines;
mod macros;
mod performance;
mod routes;
mod settings;
mod texts;
mod transcripts;
mod writes;

pub use routes::routes;
use runique::{
    axum::{extract::rejection::PathRejection, http::Uri, response::Redirect},
    http::request::Request as Page,
    prelude::*,
    serde::de::DeserializeOwned,
};

use base_web::response::Failure;
use blacklist::Blacklist;
use dashboard_frame::{
    layout::page_frame::{self, Overview, Shell},
    people::shown_members::MemberFiles,
    visit::member_visit::{Visit, render_page},
};
use inbox::{Inbox, Reader};
use macros::Macros;
use page_ticket_reviews::{self as ticket_reviews, ReviewsPage};
use performance::Performance;
use settings::Settings;
use tools::{
    figures::measures::CountedTab,
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::translated_texts::{Texts, text, texts},
};
use transcripts::Transcripts;

pub use lines::{copy_kind, new_kind, new_profile, new_question};
pub use writes::{
    act_on_ticket, add_ban, answer_member, assign, change_priority, change_tags, close, connection,
    copy_article, copy_macro, lift_ban, lock, pin, reject, remove_article, remove_connection,
    remove_macro, remove_transcript, rename, save_article, save_config, save_connection,
    save_macro, save_signature, send_panel, set_up, switch_article, switch_macro, test_connection,
    transfer, unarchive, unlock, unpin,
};

const TEMPLATE: &str = "pages/dashboard/staff/tickets.html";
/// What the forms draw again: all of it, without the frame of the dashboard.
const CONTENT: &str = "pages/dashboard/staff/_tickets_content.html";
/// What the templates call the page.
const NAME: &str = "tickets";
const PATH: &str = "/tickets";
const MODULE: &str = "tickets";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Inbox,
    Performance,
    Transcripts,
    Satisfaction,
    Macros,
    Blacklist,
    Settings,
}

impl Tab {
    const ALL: [(Self, &'static str, &'static str, &'static str); 7] = [
        (Self::Inbox, "", "e1_tickets_tab_tickets", "message-square"),
        (
            Self::Performance,
            "performance",
            "th_tab_performance",
            "trending-up",
        ),
        (
            Self::Transcripts,
            "transcripts",
            "e1_tickets_tab_transcripts",
            "file-text",
        ),
        (
            Self::Satisfaction,
            "satisfaction",
            "e1_tickets_tab_satisfaction",
            "star",
        ),
        (
            Self::Macros,
            "macros",
            "e1_tickets_tab_macros",
            "message-circle",
        ),
        (
            Self::Blacklist,
            "blacklist",
            "e1_tickets_tab_blacklist",
            "user-x",
        ),
        (
            Self::Settings,
            "config",
            "e1_tickets_tab_config",
            "settings",
        ),
    ];

    /// What follows the page in the address; empty for the first.
    fn name(self) -> &'static str {
        let own = Self::ALL.into_iter().find(|(each, ..)| *each == self);
        own.map_or("", |(_, name, ..)| name)
    }

    fn named(name: &str) -> Option<Self> {
        let mut tabs = Self::ALL.into_iter();
        let named = tabs.find(|(_, each, ..)| *each == name)?;
        Some(named.0)
    }
}

/// What the member does here, as the bot lets them.
struct Rights {
    sees: bool,
    deletes: bool,
    /// Manages the settings.
    manages: bool,
}

impl Rights {
    fn of(visit: &Visit, state: &Overview) -> Self {
        let access = visit.member.access;
        let is_admin = access.can_manage_settings();
        Self {
            // The bot keeps the tickets for the staff whose role opens them.
            sees: (is_admin || access.can_moderate()) && (is_admin || state.may_view(MODULE)),
            deletes: is_admin || state.may_delete(MODULE),
            manages: is_admin,
        }
    }
}

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

/// What `pages/dashboard/staff/tickets.html` shows.
#[derive(Serialize)]
struct TicketsPage {
    is_off: bool,
    modules: String,
    /// The member sees none of it.
    is_closed: bool,
    tabs: Vec<CountedTab>,
    /// One of them, the tab's; `None` when the bot doesn't answer.
    inbox: Option<Inbox>,
    performance: Option<Performance>,
    reviews: Option<ReviewsPage>,
    macros: Option<Macros>,
    blacklist: Option<Blacklist>,
    transcripts: Option<Transcripts>,
    settings: Option<Settings>,
    /// `/dashboard/{guild_id}/tickets`, where the forms are sent.
    here: String,
    /// Which tab, for the one whose bot doesn't answer.
    tab: &'static str,
    text: Texts,
}

pub async fn tickets(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    uri: Uri,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let name = in_path
        .ok()
        .and_then(|Path(InPath { tab })| tab)
        .unwrap_or_default();
    let Some(tab) = Tab::named(&name) else {
        return Ok(Redirect::to(&link_to(visit.guild_id(), PATH)).into_response());
    };
    let Some((shell, page)) = page_of(&engine, &visit, tab, &uri).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(if is_from_htmx(&request.headers) {
        render_page(request, CONTENT, None, NAME, &page)
    } else {
        render_page(request, TEMPLATE, Some(&shell), NAME, &page)
    })
}

/// `address`: what the tab is asked. `None` for a server the database doesn't know.
async fn page_of(
    engine: &AEngine,
    visit: &Visit,
    tab: Tab,
    address: &Uri,
) -> Result<Option<(Shell, TicketsPage)>, Failure> {
    let id = visit.guild_id();
    let name = tab.name();
    let path = format!("{PATH}/{name}").trim_end_matches('/').to_string();
    let (shell, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, &path),
        visit.timezone(engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let zone = zone?;
    let rights = Rights::of(visit, &state);
    let is_off = state.is_off(MODULE);
    let is_closed = !rights.sees;
    let mut page = TicketsPage {
        is_off,
        modules: link_to(id, "/modules"),
        is_closed,
        tabs: Tab::ALL
            .into_iter()
            .map(|(each, name, label, icon)| CountedTab {
                label: text(label),
                icon,
                href: link_to(id, format!("{PATH}/{name}").trim_end_matches('/')),
                active: each == tab,
                count: None,
            })
            .collect(),
        inbox: None,
        performance: None,
        reviews: None,
        macros: None,
        blacklist: None,
        transcripts: None,
        settings: None,
        here: link_to(id, PATH),
        tab: name,
        text: texts(texts::TEXTS),
    };
    if !is_off && !is_closed {
        let files = MemberFiles::of(visit, &state);
        match tab {
            Tab::Performance => {
                page.performance =
                    performance::load(visit, &files, &zone, read_address(address)).await;
            }
            Tab::Satisfaction => {
                page.reviews = Some(
                    ticket_reviews::load(visit, read_address(address), &path, Some(&files)).await,
                );
            }
            Tab::Macros => {
                page.macros =
                    macros::load(visit, &rights, read_address(address), &state.guild_name).await;
            }
            Tab::Blacklist => page.blacklist = blacklist::load(visit, &rights, &files, &zone).await,
            Tab::Transcripts => {
                page.transcripts = Some(
                    transcripts::load(visit, &rights, &files, &zone, read_address(address)).await,
                );
            }
            Tab::Settings => {
                page.settings = settings::load(visit, &rights, read_address(address)).await;
            }
            Tab::Inbox => {
                let reader = Reader {
                    sees_members: is_admin_or_sees_members(visit, &state),
                    guild_name: &state.guild_name,
                    state: &state,
                };
                page.inbox = Some(inbox::load(visit, reader, &zone, read_address(address)).await);
            }
        }
    }
    Ok(Some((shell, page)))
}

/// What the address asks of the tab, the usual when it can't be read.
fn read_address<T: DeserializeOwned + Default>(uri: &Uri) -> T {
    Query::<T>::try_from_uri(uri).map_or_else(|_| T::default(), |Query(asked)| asked)
}

/// Who may open the files of the members.
fn is_admin_or_sees_members(visit: &Visit, state: &Overview) -> bool {
    visit.member.access.can_manage_settings() || state.may_view("members")
}
