//! `/dashboard/{guild_id}/logs`: what happened on Discord, what changed in the
//! server, what Discord's AutoMod stopped, and where the bot writes it all.
pub(crate) mod automod_triggers;
mod event_catalog;
mod event_routing;
mod structural_changes;
mod text_comparison;
mod writes;

use runique::{http::request::Request as Page, prelude::*};

pub use self::writes::{save_routing, save_settings, try_event};

use self::{
    automod_triggers::AutomodTriggers, event_routing::Publication,
    structural_changes::StructuralChanges,
};
use super::journal_table::{Asked, Column, Entry, Journal, JournalTable, State};
use crate::common::response::Failure;
use crate::formulaires::discord_logs::{ChangeRecording, LogPlaces};
use crate::pages::dashboard::shared::route_answers::read_state;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::is_from_htmx,
        measures::PageTab,
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, text, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/moderation/discord_logs.html";
const PART: &str = "pages/dashboard/moderation/_discord_logs_content.html";
const PATH: &str = "/logs";
const MODULE: &str = "logs";

const TEXTS: &[&str] = &[
    "audit_after",
    "audit_before",
    "audit_by",
    "audit_capture_channels",
    "audit_capture_members",
    "audit_capture_messages",
    "audit_capture_roles",
    "audit_config_enabled",
    "audit_config_title",
    "audit_disabled_notice",
    "audit_filter_from",
    "audit_filter_reset",
    "audit_filter_search",
    "audit_filter_to",
    "audit_hide_diff",
    "audit_ignored_help",
    "audit_next",
    "audit_no_events",
    "audit_previous",
    "audit_reason",
    "audit_retention_help",
    "audit_saved",
    "audit_subtitle",
    "audit_title",
    "audit_view_diff",
    "banner_unsaved_leave",
    "common_reason_no_permission",
    "common_save",
    "dam_col_action",
    "dam_col_date",
    "dam_col_match",
    "dam_col_member",
    "dam_col_rule",
    "dam_desc",
    "dam_empty_desc",
    "dam_empty_title",
    "dam_events",
    "dam_period",
    "dam_top_users",
    "lg_badge_interactive",
    "lg_badge_interactive_hint",
    "lg_badge_native",
    "lg_badge_native_hint",
    "lg_cat_disable_all",
    "lg_cat_enable_all",
    "lg_default_channel",
    "lg_default_channel_desc",
    "lg_events_saved",
    "lg_filter_all",
    "lg_filter_dedicated",
    "lg_filter_off",
    "lg_filter_on",
    "lg_ignored_channels_desc",
    "lg_interactive_off_warn",
    "lg_no_match",
    "lg_no_match_hint",
    "lg_page_desc",
    "lg_page_title",
    "lg_per_event_config",
    "lg_per_event_desc",
    "lg_route_none",
    "lg_routing_filter",
    "lg_routing_search",
    "lg_routing_search_ph",
    "lg_test",
    "lg_test_save_first",
    "mp_module_off_title",
    "nav_modules",
];

static COLUMNS: [Column; 6] = [
    Column {
        key: "date",
        label: "lg_col_time",
        of: None,
    },
    Column {
        key: "user",
        label: "lg_col_actor",
        of: Some(|line| &line.author.name),
    },
    Column {
        key: "channel",
        label: "lg_col_channel",
        of: Some(|line| &line.channel),
    },
    Column {
        key: "module",
        label: "lg_col_category",
        of: Some(|line| &line.entry.module),
    },
    Column {
        key: "action",
        label: "lg_col_action",
        of: Some(|line| &line.entry.action),
    },
    Column {
        key: "type",
        label: "lg_col_type",
        of: Some(|line| &line.entry.event_type),
    },
];

static JOURNAL: Journal = Journal {
    path: PATH,
    title: "lg_page_title",
    icon: "list",
    columns: &COLUMNS,
    // The other entries are the dashboard's, on the page of the activity.
    keeps: Entry::is_of_discord,
    module_pages: &[],
    details: "lg_col_details",
    search: "lg_search_ph",
    search_label: "lg_quick_search",
    reset: "common_reset",
    empty: "lg_no_events",
    empty_hint: Some("lg_no_events_hint"),
    count: ("lg_events_count", "a", "b"),
    totals: [
        ("lg_discord_events", "lg_total"),
        ("nav_modules", "lg_sources"),
        ("lg_users", "lg_unique"),
    ],
};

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
