//! `/dashboard/{guild_id}/confessions`: what the members confided without their name,
//! who read the name of an author, and the settings.
mod bot_answers;
mod page_texts;
mod routes;
mod tabs;
mod writes;

use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use base_web::response::Failure;
use bot_answers::Answer;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    people::shown_members::MemberFiles,
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use page_texts::TEXTS;
use tabs::{Messages, SettingsTab, ShownReveal};
use tools::{
    answers::route_answers::read_answer,
    figures::measures::PageTab,
    page::page_links::link_to,
    writing::translated_texts::{Texts, text, texts},
};

pub use routes::routes;
pub use writes::{post_panel, save_settings};

const TEMPLATE: &str = "pages/dashboard/community/confessions.html";

/// What the tabs and the forms change: alone when htmx asks.
const PART: &str = "pages/dashboard/community/_confessions_content.html";

const PATH: &str = "/confessions";

const MODULE: &str = "confessions";

/// Where the words refused on Discord are chosen.
const FORBIDDEN_WORDS: &str = "/security/filters/discord";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Messages,
    Reveals,
    Settings,
}

impl Tab {
    const ALL: [(Self, &'static str, &'static str, &'static str); 3] = [
        (Self::Messages, "", "cfs_tab_messages", "message-circle"),
        (Self::Reveals, "reveals", "cfs_tab_reveals", "eye"),
        (Self::Settings, "settings", "cfs_tab_settings", "settings"),
    ];

    fn path(self) -> String {
        let (_, name, ..) = Self::ALL[self as usize];
        format!("{PATH}/{name}").trim_end_matches('/').to_string()
    }
}

/// What `pages/dashboard/community/confessions.html` shows: the tab that isn't `None`,
/// none of them when the answer can't be read.
#[derive(Serialize)]
struct ConfessionsPage {
    is_off: bool,
    module: PageModule,
    tabs: [PageTab; 3],
    /// Of the settings: their forms go under it.
    settings_address: String,
    words_address: String,
    may_manage: bool,
    messages: Option<Messages>,
    reveals: Option<Vec<ShownReveal>>,
    settings: Option<SettingsTab>,
    text: Texts,
}

#[derive(Deserialize)]
pub struct Asked {
    tab: Option<String>,
}

pub async fn confessions(
    Extension(engine): Extension<AEngine>,
    asked: Result<Path<Asked>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = asked.ok().and_then(|Path(Asked { tab })| tab);
    show(&engine, &visit, request, &asked.unwrap_or_default()).await
}

/// The tab `name` of the page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    name: &str,
) -> Result<Response, Failure> {
    let Some((tab, ..)) = Tab::ALL.into_iter().find(|(_, each, ..)| *each == name) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (shell, answer, zone, channels) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        read_answer::<Answer>(guild_confessions::read(
            visit.engine(),
            visit.member.clone()
        )),
        visit.timezone(engine),
        async {
            if tab == Tab::Settings {
                server_choices::writable_channels(visit).await
            } else {
                None
            }
        },
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let mut page = ConfessionsPage {
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
        tabs: Tab::ALL.map(|(each, _, label, icon)| PageTab {
            label: text(label),
            icon,
            href: link_to(id, &each.path()),
            active: each == tab,
        }),
        settings_address: link_to(id, &Tab::Settings.path()),
        words_address: link_to(id, FORBIDDEN_WORDS),
        may_manage: visit.member.access.can_manage_settings() || state.may_configure(MODULE),
        messages: None,
        reveals: None,
        settings: None,
        text: texts(TEXTS),
    };
    if let Some(Answer {
        config,
        confessions,
        reveals,
    }) = answer
    {
        match tab {
            Tab::Messages => page.messages = Some(Messages::of(&config, confessions, &zone)),
            Tab::Reveals => {
                let files = MemberFiles::of(visit, &state);
                let shown = |reveal| ShownReveal::of(reveal, &files, &zone);
                page.reveals = Some(reveals.into_iter().map(shown).collect());
            }
            Tab::Settings => {
                page.settings = Some(SettingsTab::of(config, channels.unwrap_or_default()));
            }
        }
    }
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        MODULE,
        &page,
    ))
}
