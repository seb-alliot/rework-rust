//! `/dashboard/{guild_id}/logs`: what happened on Discord, what changed in the
//! server, what Discord's AutoMod stopped, and where the bot writes it all.
pub mod automod_triggers;
mod event_catalog;
mod event_routing;
mod page_texts;
mod routes;
mod structural_changes;
mod text_comparison;
mod writes;

use runique::{http::request::Request as Page, prelude::*};

use self::{
    automod_triggers::AutomodTriggers, event_routing::Publication,
    structural_changes::StructuralChanges,
};
use base::common::web::response::Failure;
use guild_discord_logs::formulaires::{ChangeRecording, LogPlaces};
use page_journal_table::{Asked, JournalTable, State};
use page_texts::{JOURNAL, TEXTS};
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        answers::route_answers::read_state,
        figures::measures::PageTab,
        forms::htmx_forms::is_from_htmx,
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, text, texts},
    },
};

pub use self::writes::{save_routing, save_settings, try_event};
pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/moderation/discord_logs.html";

const PART: &str = "pages/dashboard/moderation/_discord_logs_content.html";

const PATH: &str = "/logs";

const MODULE: &str = "logs";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Journal,
    Changes,
    Publication,
    Automod,
}

impl Tab {
    /// With their address, their label and their icon.
    const ALL: [(Self, &'static str, &'static str, &'static str); 4] = [
        (Self::Journal, "/logs", "lg_tab_journal", "file-text"),
        (Self::Changes, "/logs/audit", "audit_tab", "history"),
        (
            Self::Publication,
            "/logs/config",
            "lg_tab_config",
            "settings",
        ),
        (Self::Automod, "/logs/automod", "dam_tab", "shield-alert"),
    ];

    fn path(self) -> &'static str {
        Self::ALL[self as usize].1
    }
}

/// A form that was refused, shown again as it was sent.
enum Sent {
    Recording(ChangeRecording),
    Places(LogPlaces),
}

/// What `pages/dashboard/moderation/discord_logs.html` shows: one of the tabs,
/// none when nothing answers.
#[derive(Serialize)]
struct DiscordLogsPage {
    is_off: bool,
    modules: String,
    tabs: Vec<PageTab>,
    journal: Option<JournalTable>,
    changes: Option<StructuralChanges>,
    publication: Option<Publication>,
    automod: Option<AutomodTriggers>,
    /// Why there is none.
    failure: String,
    text: Texts,
}

pub async fn discord_logs(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    show(&engine, &visit, request, None).await
}

/// The page, or its part for htmx, at the tab of the address.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    sent: Option<Sent>,
) -> Result<Response, Failure> {
    let path = request
        .get_path("tab")
        .map_or_else(|| PATH.to_string(), |tab| format!("{PATH}/{tab}"));
    show_at(engine, visit, request, &path, sent).await
}

async fn show_at(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    path: &str,
    sent: Option<Sent>,
) -> Result<Response, Failure> {
    let (shell, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
    );
    let (Some((shell, overview)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let is_admin = visit.member.access.can_manage_settings();
    let may_configure =
        is_admin || overview.may_configure(MODULE) || overview.may_configure("settings");
    let tabs = Tab::ALL
        .into_iter()
        .filter(|(tab, ..)| *tab != Tab::Publication || may_configure);
    let Some((tab, ..)) = tabs.clone().find(|(tab, ..)| tab.path() == path) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };

    let id = visit.guild_id();
    let is_off = overview.is_off(MODULE);
    let mut page = DiscordLogsPage {
        is_off,
        modules: link_to(id, "/modules"),
        tabs: tabs
            .map(|(each, path, label, icon)| PageTab {
                label: text(label),
                icon,
                href: link_to(id, path),
                active: each == tab,
            })
            .collect(),
        journal: None,
        changes: None,
        publication: None,
        automod: None,
        failure: text(match tab {
            Tab::Changes => "audit_error",
            Tab::Automod => "dam_error",
            Tab::Journal | Tab::Publication => "common_error_occurred",
        }),
        text: texts(TEXTS),
    };
    if !is_off {
        match tab {
            Tab::Journal => {
                let asked: Asked = request.query().unwrap_or_default();
                let state = read_state::<State>(visit).await;
                page.journal = state.map(|state| JOURNAL.table(state, asked, id, &zone));
            }
            Tab::Changes => {
                let sent = match sent {
                    Some(Sent::Recording(form)) => Some(form),
                    _ => None,
                };
                page.changes =
                    StructuralChanges::ask(visit, &request, &zone, is_admin, sent).await?;
            }
            Tab::Publication => {
                let sent = match sent {
                    Some(Sent::Places(form)) => Some(form),
                    _ => None,
                };
                let address = link_to(id, tab.path());
                let publication = Publication::ask(visit, &request, address, is_admin, sent);
                page.publication = Some(publication.await?);
            }
            Tab::Automod => {
                let asked: automod_triggers::Asked = request.query().unwrap_or_default();
                page.automod = AutomodTriggers::ask(visit, &asked, &zone).await;
            }
        }
    }
    let template = if is_from_htmx(&request.headers) {
        PART
    } else {
        TEMPLATE
    };
    Ok(render_page(request, template, Some(&shell), "logs", &page))
}
