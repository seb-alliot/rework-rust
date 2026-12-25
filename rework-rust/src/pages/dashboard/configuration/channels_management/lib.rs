//! `/dashboard/{guild_id}/channels-management`: what the bot does in the channels
//! of the server. Each tab saves its own settings.
mod answer;
pub mod choice_cards;
mod one_channel;
mod page_content;
mod routes;
mod rows;
mod said_by_the_bot;
mod texts;
mod threads;
mod voice;
mod writes;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use base::common::web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use page_content::{show, unsaved};
use tools::page::page_links::link_to;

pub use routes::routes;
pub use rows::{
    change_button, change_counter, change_generator, change_naming_rule, change_question,
    new_counter, new_generator, new_question, save_button, save_counter, save_generator,
    save_naming_rule, save_question,
};
pub use writes::{
    change_channel, change_open_channel, change_panel, change_pinned, change_rules, save_panel,
    save_rules, save_settings, scan_history,
};

const TEMPLATE: &str = "pages/dashboard/configuration/channels_management.html";

/// What the tabs, the buttons and the forms change, for htmx.
const PART: &str = "pages/dashboard/configuration/_channels_management_content.html";

const PATH: &str = "/channels-management";

const MODULE: &str = "auto_thread";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    ByChannel,
    AutoThread,
    Pinned,
    Counters,
    TempVoice,
    AccessRequests,
    Honeypot,
}

impl Tab {
    const ALL: [(Self, &'static str, &'static str, &'static str); 7] = [
        (Self::ByChannel, "", "cm_tab_by_channel", "hash"),
        (
            Self::AutoThread,
            "auto-thread",
            "cm_tab_auto_thread",
            "git-branch",
        ),
        (Self::Pinned, "sticky", "cm_tab_sticky", "pin"),
        (Self::Counters, "stats", "cm_tab_stats", "bar-chart"),
        (Self::TempVoice, "temp-voice", "cm_tab_temp_voice", "mic"),
        (
            Self::AccessRequests,
            "access-requests",
            "cm_tab_access_requests",
            "key",
        ),
        (
            Self::Honeypot,
            "honeypot",
            "cm_tab_honeypot",
            "shield-alert",
        ),
    ];

    /// `by-channel` is the first tab too, as the old dashboard links it.
    fn named(name: Option<&str>) -> Option<Self> {
        let name = name.unwrap_or_default();
        if name == "by-channel" {
            return Some(Self::ByChannel);
        }
        Self::ALL
            .into_iter()
            .find_map(|(tab, each, ..)| (each == name).then_some(tab))
    }

    fn path(self) -> String {
        let (_, name, ..) = Self::ALL[self as usize];
        if name.is_empty() {
            PATH.to_string()
        } else {
            format!("{PATH}/{name}")
        }
    }
}

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

#[derive(Clone, Default, Deserialize)]
pub struct Asked {
    /// The part of the temporary channels.
    sub: Option<String>,
    /// The automatic threads and the panel being edited, saved or not.
    config: Option<String>,
    panel: Option<String>,
    /// The channel a new one starts with, or the one that is opened in the list.
    channel: Option<String>,
}

impl Asked {
    /// The address of `tab` as it is shown.
    fn address(&self, guild_id: &str, tab: Tab) -> String {
        let asked = [
            ("sub", &self.sub),
            ("config", &self.config),
            ("panel", &self.panel),
            ("channel", &self.channel),
        ];
        let asked: Vec<String> = asked
            .into_iter()
            .filter_map(|(name, value)| {
                let value = urlencoding::encode(value.as_deref()?);
                Some(format!("{name}={value}"))
            })
            .collect();
        let page = link_to(guild_id, &tab.path());
        if asked.is_empty() {
            page
        } else {
            format!("{page}?{}", asked.join("&"))
        }
    }
}

pub async fn channels_management(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let in_path = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let Query(asked) = asked.unwrap_or_default();
    let Some(tab) = Tab::named(in_path.as_deref()) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Box::pin(show(&engine, &visit, request, tab, &asked)).await
}
