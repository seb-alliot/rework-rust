//! `/dashboard/{guild_id}/tickets/{tab}`: the inbox, how the support does, what
//! the members think of it, its prepared answers, who may not open a ticket and
//! the transcripts, and the settings.
mod blacklist;
mod inbox;
mod macros;
mod performance;
mod settings;
mod texts;
mod transcripts;

use runique::{
    axum::{extract::rejection::PathRejection, http::Uri, response::Redirect},
    prelude::*,
    serde::de::DeserializeOwned,
};

use crate::common::response::Failure;
use crate::pages::dashboard::{
    general::ticket_reviews::{self, ReviewsPage},
    layout::page_frame::{self, Overview},
    shared::{
        measures::CountedTab,
        member_visit::Visit,
        page_links::link_to,
        shown_members::MemberFiles,
        translated_texts::{Texts, text, texts},
    },
};
use blacklist::Blacklist;
use inbox::{Inbox, Reader};
use macros::Macros;
use performance::Performance;
use settings::Settings;
use transcripts::Transcripts;

const TEMPLATE: &str = "pages/dashboard/staff/tickets.html";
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
    /// Which tab, for the one whose bot doesn't answer.
    tab: &'static str,
    text: Texts,
}

pub async fn tickets(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    uri: Uri,
    visit: Visit,
) -> Result<Response, Failure> {
    let name = in_path
        .ok()
        .and_then(|Path(InPath { tab })| tab)
        .unwrap_or_default();
    let id = visit.guild_id();
    let Some((tab, name, ..)) = Tab::ALL.into_iter().find(|(_, each, ..)| *each == name) else {
        return Ok(Redirect::to(&link_to(id, PATH)).into_response());
    };
    let path = format!("{PATH}/{name}").trim_end_matches('/').to_string();
    let (shell, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, &path),
        visit.timezone(&engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let rights = Rights::of(&visit, &state);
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
        tab: name,
        text: texts(texts::TEXTS),
    };
    if !is_off && !is_closed {
        let files = MemberFiles::of(&visit, &state);
        match tab {
            Tab::Performance => {
                page.performance = performance::load(&visit, &files, &zone, asked(&uri)).await;
            }
            Tab::Satisfaction => {
                page.reviews =
                    Some(ticket_reviews::load(&visit, asked(&uri), &path, Some(&files)).await);
            }
            Tab::Macros => {
                page.macros = macros::load(&visit, &rights, asked(&uri), &state.guild_name).await;
            }
            Tab::Blacklist => {
                page.blacklist = blacklist::load(&visit, &rights, &files, &zone).await
            }
            Tab::Transcripts => {
                page.transcripts =
                    Some(transcripts::load(&visit, &rights, &files, &zone, asked(&uri)).await);
            }
            Tab::Settings => {
                page.settings = settings::load(&visit, &rights, asked(&uri)).await;
            }
            Tab::Inbox => {
                let reader = Reader {
                    sees_members: is_admin_or_sees_members(&visit, &state),
                    guild_name: &state.guild_name,
                    state: &state,
                };
                page.inbox = Some(inbox::load(&visit, reader, &zone, asked(&uri)).await);
            }
        }
    }
    Ok(visit.show(TEMPLATE, &shell, "tickets", &page).await)
}

/// What the address asks of the tab, the usual when it can't be read.
fn asked<T: DeserializeOwned + Default>(uri: &Uri) -> T {
    Query::<T>::try_from_uri(uri).map_or_else(|_| T::default(), |Query(asked)| asked)
}

/// Who may open the files of the members.
fn is_admin_or_sees_members(visit: &Visit, state: &Overview) -> bool {
    visit.member.access.can_manage_settings() || state.may_view("members")
}
