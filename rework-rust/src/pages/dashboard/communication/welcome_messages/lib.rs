//! `/dashboard/{guild_id}/announcement`, also opened as `/welcome`: what the
//! bot says to a member who arrives, leaves or boosts, the roles it gives
//! alone, the thread it opens for a newcomer, and the tests of several welcomes.
mod answer;
mod auto_roles;
mod experiments;
mod guide;
mod messages;
mod routes;
mod texts;
mod thread;
mod thread_writes;
mod writes;

use runique::{http::request::Request as Page, prelude::*};

use answer::{Experiments, MessagesAnswer, ShieldAnswer, ThreadAnswer};
use auto_roles::AutoRoles;
use base::common::web::response::Failure;
use experiments::ExperimentsTab;
use guide::{EXAMPLE, Example, Guide};
use guild_core::access::Own;
use guild_raid_protection as raid_protection;
use guild_welcome as welcome;
use guild_welcome_experiments as welcome_experiments;
use messages::MessageForm;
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
        writing::translated_texts::{Texts, text, texts},
    },
};
use thread::ThreadTab;

pub use self::{
    thread_writes::{new_page, new_step, save_pages, save_steps},
    writes::{
        change_experiment, create_experiment, new_version, rescan_roles, save_settings,
        ship_version,
    },
};
pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/communication/welcome_messages.html";

/// What the tabs and the forms change, for htmx.
const PART: &str = "pages/dashboard/communication/_welcome_messages_content.html";

/// Its place in the menu, whichever address opened it.
const PATH: &str = "/announcement";

const OTHER_PATH: &str = "/welcome";

/// The module, and its section.
const MODULE: &str = "welcome_goodbye";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Arrival,
    Departure,
    Boost,
    AutoRoles,
    Thread,
    Experiments,
}

impl Tab {
    /// Each with the end of its address, its text and its icon.
    const ALL: [(Self, &'static str, &'static str, &'static str); 6] = [
        (Self::Arrival, "", "announcements_tab_welcome", "door-open"),
        (
            Self::Departure,
            "/leave",
            "announcements_tab_leave",
            "log-out",
        ),
        (Self::Boost, "/boost", "announcements_tab_boost", "zap"),
        (
            Self::AutoRoles,
            "/autoroles",
            "announcements_tab_autoroles",
            "shield",
        ),
        (
            Self::Thread,
            "/thread",
            "announcements_tab_thread",
            "message-circle",
        ),
        (Self::Experiments, "/experiments", "wx_tab", "git-branch"),
    ];

    /// Any other name opens the arrival.
    fn named(name: Option<&str>) -> Self {
        Self::ALL
            .into_iter()
            .find_map(|(tab, each, ..)| (name == each.strip_prefix('/')).then_some(tab))
            .unwrap_or(Self::Arrival)
    }

    fn end(self) -> &'static str {
        Self::ALL
            .into_iter()
            .find_map(|(tab, end, ..)| (tab == self).then_some(end))
            .unwrap_or_default()
    }
}

/// What `pages/dashboard/communication/welcome_messages.html` shows, and its part.
#[derive(Serialize)]
struct WelcomePage {
    is_off: bool,
    may_manage: bool,
    /// Where its forms are sent, which the tab opened doesn't change.
    address: String,
    modules: String,
    tabs: Vec<PageTab>,
    guide: Guide,
    example: Example,
    /// Those of the menu of the thread: their panel stays when the tab changes.
    emojis: Emojis,
    /// One of them, the tab's; none when the bot doesn't answer.
    message: Option<MessageForm>,
    auto_roles: Option<AutoRoles>,
    thread: Option<ThreadTab>,
    experiments: Option<ExperimentsTab>,
    text: Texts,
}

pub async fn announcement(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    open(PATH, &engine, &visit, request).await
}

/// The same page, at its other address.
pub async fn welcome(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    open(OTHER_PATH, &engine, &visit, request).await
}

async fn open(
    base: &str,
    engine: &AEngine,
    visit: &Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = Tab::named(request.get_path("tab"));
    let results = request.get_query("results").map(str::to_string);
    show(base, engine, visit, request, tab, results.as_deref()).await
}

/// The page, or its part for htmx. `base`: the address it was opened at, which its
/// tabs keep; `opened_results`: the test whose results are open.
async fn show(
    base: &str,
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
    opened_results: Option<&str>,
) -> Result<Response, Failure> {
    let Some((shell, state)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let mut page = WelcomePage {
        is_off,
        may_manage,
        address: link_to(id, PATH),
        modules: link_to(id, "/modules"),
        tabs: Tab::ALL
            .into_iter()
            .map(|(each, end, label, icon)| PageTab {
                label: text(label),
                icon,
                href: link_to(id, &format!("{base}{end}")),
                active: each == tab,
            })
            .collect(),
        guide: Guide::of(tab),
        example: EXAMPLE,
        emojis: Emojis::of(id),
        message: None,
        auto_roles: None,
        thread: None,
        experiments: None,
        text: texts(texts::TEXTS),
    };
    match tab {
        _ if is_off => {}
        Tab::Arrival | Tab::Departure | Tab::Boost => {
            if let Some(saved) = read_answer::<MessagesAnswer>(welcome::messages::read(
                visit.engine(),
                visit.member.clone(),
            ))
            .await
            {
                let channels = form_choices::writable_channels(visit)
                    .await
                    .unwrap_or_default();
                let form = match tab {
                    Tab::Departure => messages::departure,
                    Tab::Boost => messages::boost,
                    _ => messages::arrival_message,
                };
                page.message = Some(form(&saved.config, channels));
            }
        }
        Tab::AutoRoles => {
            let (saved, shield) = tokio::join!(
                read_answer::<MessagesAnswer>(welcome::messages::read(
                    visit.engine(),
                    visit.member.clone()
                )),
                read_answer::<ShieldAnswer>(raid_protection::settings::read(
                    visit.engine(),
                    Own(visit.member.clone())
                )),
            );
            if let Some(saved) = saved {
                let roles = form_choices::roles(visit).await.unwrap_or_default();
                let shield = shield.and_then(|shield| shield.config);
                page.auto_roles = Some(auto_roles::load(&saved.config, shield, roles));
            }
        }
        Tab::Thread => {
            if let Some(saved) = read_answer::<ThreadAnswer>(welcome::thread::read(
                visit.engine(),
                visit.member.clone(),
            ))
            .await
            {
                let channels = form_choices::writable_channels(visit)
                    .await
                    .unwrap_or_default();
                let roles = form_choices::roles(visit).await.unwrap_or_default();
                page.thread = Some(thread::load(visit, saved.config, channels, roles));
            }
        }
        Tab::Experiments => {
            if let Some(listed) = read_answer::<Experiments>(welcome_experiments::read(
                visit.engine(),
                visit.member.clone(),
            ))
            .await
            {
                let zone = visit.timezone(engine).await?;
                let here = link_to(id, &format!("{base}{}", tab.end()));
                let shown = experiments::load(visit, listed, &zone, &here, opened_results);
                page.experiments = Some(shown.await);
            }
        }
    }
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "welcome", &page))
}
