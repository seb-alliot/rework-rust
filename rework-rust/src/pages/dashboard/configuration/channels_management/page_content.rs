//! What the page shows of what is asked.
use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, MODULE, PART, PATH, TEMPLATE, Tab, said_by_the_bot, texts::TEXTS};
use crate::{
    one_channel::{
        by_channel::{self, ByChannel},
        honeypot::{self, Honeypot},
        pinned_messages::{self, PinnedMessages},
    },
    threads::{
        auto_threads::{self, AutoThreads},
        thread_panels::{self, ThreadPanels},
    },
    voice::{
        access_requests::{self, AccessRequests},
        counters::{self, Counters},
        temp_voice::{self, TempVoice},
    },
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    people::shown_members::MemberFiles,
    visit::member_visit::{Visit, render_page},
};
use forms_channels_management::{
    AccessToTempChannels, ChannelFeature, NamingRule, OwnCounter, PanelButton, PanelQuestion,
    PinnedMessage, RenamedChannel, RenamedOpenChannel, ReservedOpenChannel, SentSettings,
    TrapChannel, VoiceGenerator,
};
use tools::{
    figures::measures::PageTab,
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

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
    module: PageModule,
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
    text: &'static Texts,
}

/// The question asked before edits are lost.
pub(super) fn unsaved() -> String {
    text_with("banner_unsaved_desc", &[("page", &text("cm_page_label"))])
}

/// The page, or its part for htmx.
pub(super) async fn show(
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
        module: PageModule::of(&state, id, MODULE, PATH),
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
        text: kept_texts(TEXTS),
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
            Tab::Counters => page.counters = Box::pin(counters::load(visit)).await,
            Tab::TempVoice => {
                let here = link_to(id, &tab.path());
                let members = MemberFiles::of(visit, &state);
                page.temp_voice = Box::pin(temp_voice::load(
                    visit,
                    &members,
                    &here,
                    asked.sub.as_deref(),
                ))
                .await;
            }
            Tab::AccessRequests => page.access = Box::pin(access_requests::load(visit)).await,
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
