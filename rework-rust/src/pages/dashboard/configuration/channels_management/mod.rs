//! `/dashboard/{guild_id}/channels-management`: what the bot does in the channels
//! of the server. Each tab saves its own settings.
mod access_requests;
mod answer;
mod auto_threads;
mod by_channel;
pub(crate) mod choice_cards;
mod counters;
mod honeypot;
mod pinned_messages;
mod said_by_the_bot;
mod temp_voice;
mod texts;
mod thread_panels;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::*,
};

use crate::common::response::Failure;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        measures::PageTab,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, texts},
    },
};
use access_requests::AccessRequests;
use auto_threads::AutoThreads;
use by_channel::ByChannel;
use counters::Counters;
use honeypot::Honeypot;
use pinned_messages::PinnedMessages;
use temp_voice::TempVoice;
use thread_panels::ThreadPanels;

const TEMPLATE: &str = "pages/dashboard/configuration/channels_management.html";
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

#[derive(Default, Deserialize)]
pub struct Asked {
    /// The part of the temporary channels.
    sub: Option<String>,
    /// The automatic threads and the panel being edited; `new` for a new one.
    config: Option<String>,
    panel: Option<String>,
    /// The channel a new one starts with.
    channel: Option<String>,
}

/// What `pages/dashboard/configuration/channels_management.html` shows.
#[derive(Serialize)]
struct ChannelsPage {
    is_off: bool,
    may_manage: bool,
    modules: String,
    tabs: Vec<PageTab>,
    /// What the bot may refuse, by code, and what it may say once it saved.
    reasons: Texts,
    notices: Texts,
    /// One of them, the tab's; none when the bot doesn't answer.
    by_channel: Option<ByChannel>,
    auto_threads: Option<AutoThreads>,
    thread_panels: Option<ThreadPanels>,
    pinned: Option<PinnedMessages>,
    counters: Option<Counters>,
    temp_voice: Option<TempVoice>,
    access: Option<AccessRequests>,
    honeypot: Option<Honeypot>,
    text: Texts,
}

pub async fn channels_management(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let in_path = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let Query(asked) = asked.unwrap_or_default();
    let Some(tab) = Tab::named(in_path.as_deref()) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let Some((shell, state)) = page_frame::load(&engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let mut page = ChannelsPage {
        is_off: state.is_off(MODULE),
        may_manage: visit.member.access.can_manage_settings() || state.may_configure(MODULE),
        modules: link_to(id, "/modules"),
        tabs: Tab::ALL
            .into_iter()
            .map(|(each, _, label, icon)| PageTab {
                label: text(label),
                icon,
                href: link_to(id, &each.path()),
                active: each == tab,
            })
            .collect(),
        reasons: said_by_the_bot::refusals(),
        notices: said_by_the_bot::notices(),
        by_channel: None,
        auto_threads: None,
        thread_panels: None,
        pinned: None,
        counters: None,
        temp_voice: None,
        access: None,
        honeypot: None,
        text: texts(texts::TEXTS),
    };
    if !page.is_off {
        match tab {
            Tab::ByChannel => page.by_channel = by_channel::load(&visit).await,
            Tab::AutoThread => {
                let here = link_to(id, &tab.path());
                (page.auto_threads, page.thread_panels) = tokio::join!(
                    auto_threads::load(&visit, &here, &asked),
                    thread_panels::load(&visit, &here, &asked),
                );
            }
            Tab::Pinned => page.pinned = pinned_messages::load(&visit).await,
            Tab::Counters => page.counters = counters::load(&visit).await,
            Tab::TempVoice => {
                let here = link_to(id, &tab.path());
                page.temp_voice = temp_voice::load(&visit, &here, asked.sub.as_deref()).await;
            }
            Tab::AccessRequests => page.access = access_requests::load(&visit).await,
            Tab::Honeypot => page.honeypot = honeypot::load(&visit).await,
        }
    }
    Ok(visit.show(TEMPLATE, &shell, "channels", &page).await)
}
