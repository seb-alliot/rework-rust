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
mod rows;
mod said_by_the_bot;
mod temp_voice;
mod texts;
mod thread_drafts;
mod thread_panels;
mod writes;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use crate::common::response::Failure;
use crate::formulaires::channels_management::{
    AccessToTempChannels, ChannelFeature, NamingRule, OwnCounter, PanelButton, PanelQuestion,
    PinnedMessage, RenamedChannel, RenamedOpenChannel, ReservedOpenChannel, SentSettings,
    TrapChannel, VoiceGenerator,
};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::is_from_htmx,
        measures::PageTab,
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};
use access_requests::AccessRequests;
use auto_threads::AutoThreads;
use by_channel::ByChannel;
use counters::Counters;
use honeypot::Honeypot;
use pinned_messages::PinnedMessages;
pub use rows::{
    change_button, change_counter, change_generator, change_naming_rule, change_question,
    new_counter, new_generator, new_question, save_button, save_counter, save_generator,
    save_naming_rule, save_question,
};
use temp_voice::TempVoice;
use thread_panels::ThreadPanels;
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

/// What the parts of the page send. Each draws its own fields.
#[derive(Serialize)]
struct PageForms {
    settings: SentSettings,
    counter: OwnCounter,
    generator: VoiceGenerator,
    naming_rule: NamingRule,
    button: PanelButton,
    question: PanelQuestion,
    pinned: PinnedMessage,
    access: AccessToTempChannels,
    trap: TrapChannel,
    feature: ChannelFeature,
    renamed: RenamedChannel,
    renamed_open: RenamedOpenChannel,
    reserved: ReservedOpenChannel,
}

/// What `pages/dashboard/configuration/channels_management.html` shows.
#[derive(Serialize)]
struct ChannelsPage {
    is_off: bool,
    may_manage: bool,
    modules: String,
    tabs: Vec<PageTab>,
    /// The page, before the name of a tab, and the tab as it is shown.
    home: String,
    address: String,
    forms: PageForms,
    /// What `auto_threads.js` refuses, by code.
    reasons: Texts,
    /// The question before edits are lost.
    unsaved: String,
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
    request: Page,
) -> Result<Response, Failure> {
    let in_path = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let Query(asked) = asked.unwrap_or_default();
    let Some(tab) = Tab::named(in_path.as_deref()) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    show(&engine, &visit, request, tab, &asked).await
}

/// The question asked before edits are lost.
fn unsaved() -> String {
    text_with("banner_unsaved_desc", &[("page", &text("cm_page_label"))])
}

/// The page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
    asked: &Asked,
) -> Result<Response, Failure> {
    let Some((shell, state)) = page_frame::load(engine, &visit.member, PATH).await? else {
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
        home: link_to(id, PATH),
        address: asked.address(id, tab),
        forms: PageForms {
            settings: request.form(SentSettings::NAME),
            counter: request.form(OwnCounter::NAME),
            generator: request.form(VoiceGenerator::NAME),
            naming_rule: request.form(NamingRule::NAME),
            button: request.form(PanelButton::NAME),
            question: request.form(PanelQuestion::NAME),
            pinned: request.form(PinnedMessage::NAME),
            access: request.form(AccessToTempChannels::NAME),
            trap: request.form(TrapChannel::NAME),
            feature: request.form(ChannelFeature::NAME),
            renamed: request.form(RenamedChannel::NAME),
            renamed_open: request.form(RenamedOpenChannel::NAME),
            reserved: request.form(ReservedOpenChannel::NAME),
        },
        reasons: said_by_the_bot::refusals(),
        unsaved: unsaved(),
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
            Tab::ByChannel => {
                page.by_channel = by_channel::load(visit, asked.channel.as_deref()).await;
            }
            Tab::AutoThread => {
                let here = link_to(id, &tab.path());
                (page.auto_threads, page.thread_panels) = tokio::join!(
                    auto_threads::load(visit, &here, asked),
                    thread_panels::load(visit, &here, asked),
                );
            }
            Tab::Pinned => page.pinned = pinned_messages::load(visit).await,
            Tab::Counters => page.counters = counters::load(visit).await,
            Tab::TempVoice => {
                let here = link_to(id, &tab.path());
                page.temp_voice = temp_voice::load(visit, &here, asked.sub.as_deref()).await;
            }
            Tab::AccessRequests => page.access = access_requests::load(visit).await,
            Tab::Honeypot => page.honeypot = honeypot::load(visit).await,
        }
    }
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "channels", &page))
}
