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
mod tabs;
mod texts;
mod transcripts;
mod writes;

pub use routes::routes;
use runique::chrono_tz::Tz;
use runique::{
    axum::{extract::rejection::PathRejection, http::Uri, response::Redirect},
    http::request::Request as Page,
    prelude::*,
    serde::de::DeserializeOwned,
};

use base_web::response::Failure;
use blacklist::{Bans, Blacklist};
use dashboard_frame::{
    layout::{
        page_frame::{self, Overview, Shell},
        page_module::PageModule,
    },
    people::shown_members::MemberFiles,
    visit::member_visit::{Visit, render_page},
};
use inbox::Inbox;
use macros::Macros;
use page_ticket_reviews::{self as ticket_reviews, ReviewsPage};
use performance::{Performance, Stats};
use settings::Settings;
use tabs::{Tab, tabs};
use tools::{
    figures::measures::CountedTab,
    page::page_links::link_to,
    writing::translated_texts::{Texts, texts},
};
use transcripts::Transcripts;

pub use lines::{copy_kind, new_kind, new_profile, new_question};
pub use writes::{
    act_on_ticket, add_ban, answer_member, assign, change_priority, change_tags, close, connection,
    copy_article, copy_macro, lift_ban, lock, pin, reject, remove_article, remove_connection,
    remove_macro, remove_transcript, rename, save_article, save_config, save_connection,
    save_macro, save_signature, search_foreign_tickets, send_panel, set_up, switch_article,
    switch_macro, take_foreign_tickets, test_connection, transfer, unarchive, unlock, unpin,
};

const TEMPLATE: &str = "pages/dashboard/staff/tickets.html";
/// What the forms draw again: all of it, without the frame of the dashboard.
const CONTENT: &str = "pages/dashboard/staff/_tickets_content.html";
/// What the templates call the page.
const NAME: &str = "tickets";
const PATH: &str = "/tickets";
const MODULE: &str = "tickets";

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
#[derive(Default, Serialize)]
struct TicketsPage<'a> {
    is_off: bool,
    /// Always given.
    module: Option<PageModule>,
    /// The member sees none of it.
    is_closed: bool,
    tabs: Vec<CountedTab>,
    /// One of them, the tab's; `None` when the bot doesn't answer.
    inbox: Option<&'a Inbox>,
    performance: Option<Performance<'a>>,
    reviews: Option<&'a ReviewsPage>,
    macros: Option<Macros<'a>>,
    blacklist: Option<Blacklist<'a>>,
    transcripts: Option<Transcripts<'a>>,
    settings: Option<Settings<'a>>,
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
    let headers = request.headers.clone();
    let shown = show(&engine, &visit, tab, &uri, &headers, |shell, page| {
        let template = if shell.is_some() { TEMPLATE } else { CONTENT };
        render_page(request, template, shell, NAME, page)
    });
    let shown = shown.await?;
    Ok(shown.unwrap_or_else(|| StatusCode::NOT_FOUND.into_response()))
}

/// What the bot answered about a tab.
enum Read {
    Inbox(Box<Inbox>),
    Performance(performance::Shown, Option<Stats>),
    Reviews(Box<ReviewsPage>),
    Macros(macros::Asked, Option<macros::Answers>),
    Blacklist(Option<Bans>),
    Transcripts(transcripts::Read),
    Settings(settings::Asked, Option<settings::Answers>),
}

/// `address`: what the tab is asked.
async fn read_tab(visit: &Visit, state: &Overview, zone: &Tz, tab: Tab, address: &Uri) -> Read {
    match tab {
        Tab::Inbox => {
            let asked = read_address(address);
            Read::Inbox(Box::new(inbox::load(visit, state, zone, asked).await))
        }
        Tab::Performance => {
            let shown = performance::Shown::of(&read_address(address));
            Read::Performance(shown, performance::read(visit, shown, zone).await)
        }
        Tab::Satisfaction => {
            let files = MemberFiles::of(visit, state);
            let path = format!("{PATH}/{}", tab.name());
            let asked = read_address(address);
            let reviews = ticket_reviews::load(visit, asked, &path, Some(&files)).await;
            Read::Reviews(Box::new(reviews))
        }
        Tab::Macros => {
            let asked: macros::Asked = read_address(address);
            let answers = macros::Answers::read(visit, &asked).await;
            Read::Macros(asked, answers)
        }
        Tab::Blacklist => Read::Blacklist(blacklist::read(visit).await),
        Tab::Transcripts => {
            Read::Transcripts(transcripts::Read::of(visit, read_address(address)).await)
        }
        Tab::Settings => {
            let answers = settings::Answers::read(visit).await;
            Read::Settings(read_address(address), answers)
        }
    }
}

/// Has `draw` answer with the page, whose `tab` is asked `address`. `None` for a server
/// the database doesn't know.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    tab: Tab,
    address: &Uri,
    headers: &HeaderMap,
    draw: impl FnOnce(Option<&Shell>, &TicketsPage) -> Response,
) -> Result<Option<Response>, Failure> {
    let id = visit.guild_id();
    let path = format!("{PATH}/{}", tab.name());
    let (shell, zone) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, path.trim_end_matches('/'), headers),
        visit.timezone(engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let zone = zone?;
    let rights = Rights::of(visit, &state);
    let is_off = state.is_off(MODULE);
    let read = if is_off || !rights.sees {
        None
    } else {
        Some(read_tab(visit, &state, &zone, tab, address).await)
    };
    let mut page = TicketsPage {
        is_off,
        module: Some(PageModule::of(
            &state,
            id,
            MODULE,
            path.trim_end_matches('/'),
        )),
        is_closed: !rights.sees,
        tabs: tabs(id, tab),
        here: link_to(id, PATH),
        tab: tab.name(),
        text: texts(texts::TEXTS),
        ..TicketsPage::default()
    };
    let files = MemberFiles::of(visit, &state);
    match &read {
        None => {}
        Some(Read::Inbox(inbox)) => page.inbox = Some(inbox),
        Some(Read::Performance(shown, stats)) => {
            let stats = stats.as_ref();
            page.performance = stats.map(|stats| performance::shown(id, *shown, stats, &files));
        }
        Some(Read::Reviews(reviews)) => page.reviews = Some(reviews),
        Some(Read::Macros(asked, answers)) => {
            let answers = answers.as_ref();
            page.macros =
                answers.map(|answers| answers.shown(visit, &rights, asked, &state.guild_name));
        }
        Some(Read::Blacklist(bans)) => {
            page.blacklist = bans.as_ref().map(|bans| bans.shown(&rights, &files, &zone));
        }
        Some(Read::Transcripts(read)) => {
            page.transcripts = Some(read.shown(visit, &rights, &files, &zone));
        }
        Some(Read::Settings(asked, answers)) => {
            let answers = answers.as_ref();
            page.settings = answers.map(|answers| answers.shown(visit, &rights, asked));
        }
    }
    Ok(Some(draw(shell.as_ref(), &page)))
}

/// What the address asks of the tab, the usual when it can't be read.
fn read_address<T: DeserializeOwned + Default>(uri: &Uri) -> T {
    Query::<T>::try_from_uri(uri).map_or_else(|_| T::default(), |Query(asked)| asked)
}
