//! `/dashboard/{guild_id}/logs/settings`: how the logs look on Discord, the
//! channels they go to, the kinds that are written, and what is kept of the
//! changes of the server.
mod capture;
mod channels;
mod display;
mod event_catalog;
mod page_texts;
mod preview;
mod routes;
mod saved;
mod server_channels;
mod types;
mod writes;

use runique::{http::request::Request as Page, prelude::*};

use self::{
    capture::Capture, channels::Channels, display::Display, page_texts::TEXTS, saved::Saved,
    types::Types,
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::{Visit, render_page},
};
use tools::{
    page::page_links::link_to,
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/moderation/log_settings.html";

const PATH: &str = "/logs/settings";

/// The page of the logs: the menu has this one.
const LOGS_PATH: &str = "/logs";

const MODULE: &str = "logs";

/// What the forms draw again.
#[derive(Clone, Copy)]
enum Part {
    Display,
    Channels,
    Types,
    Capture,
}

impl Part {
    fn template(self) -> &'static str {
        match self {
            Self::Display => "pages/dashboard/moderation/_log_settings_display.html",
            Self::Channels => "pages/dashboard/moderation/_log_settings_channels.html",
            Self::Types => "pages/dashboard/moderation/_log_settings_types.html",
            Self::Capture => "pages/dashboard/moderation/_log_settings_capture.html",
        }
    }
}

/// What `pages/dashboard/moderation/log_settings.html` and its parts show.
#[derive(Serialize)]
struct LogSettingsPage {
    is_off: bool,
    /// `None` for a part drawn alone, which is under the header.
    module: Option<PageModule>,
    back: String,
    may_configure: bool,
    display: Option<Display>,
    channels: Option<Channels>,
    /// `None` when they can't be read.
    types: Option<Types>,
    /// For who manages the server.
    capture: Option<Capture>,
    text: &'static Texts,
}

impl LogSettingsPage {
    /// Nothing to set yet.
    fn empty(guild_id: &str) -> Self {
        Self {
            is_off: false,
            module: None,
            back: link_to(guild_id, LOGS_PATH),
            may_configure: true,
            display: None,
            channels: None,
            types: None,
            capture: None,
            text: kept_texts(TEXTS),
        }
    }
}

/// The address of a form of the page.
fn address_of(guild_id: &str, form: &str) -> String {
    format!("{}/{form}", link_to(guild_id, PATH))
}

pub async fn log_settings(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let shell = page_frame::load(&engine, &visit.member, LOGS_PATH).await?;
    let Some((shell, overview)) = shell else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let guild_id = visit.guild_id();
    let is_admin = visit.member.access.can_manage_settings();
    let mut page = LogSettingsPage::empty(guild_id);
    page.is_off = overview.is_off(MODULE);
    page.module = Some(PageModule::of(&overview, guild_id, MODULE, PATH));
    page.may_configure =
        is_admin || overview.may_configure(MODULE) || overview.may_configure("settings");
    if !page.is_off && page.may_configure {
        let capture = async {
            if is_admin {
                Some(Capture::ask(&visit).await)
            } else {
                None
            }
        };
        let (saved, zone, capture) =
            tokio::join!(Saved::of(&engine, &visit), visit.timezone(&engine), capture);
        let saved = saved?;
        page.display = Some(Display::of(&saved, guild_id, &zone?));
        page.channels = Some(Channels::of(&saved, guild_id));
        page.types = Types::ask(&visit, &saved).await;
        page.capture = capture;
    }
    Ok(render_page(
        request,
        TEMPLATE,
        Some(&shell),
        "log_settings",
        &page,
    ))
}

/// A part of the page alone, as it is saved now.
fn drawn(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    part: Part,
) -> impl Future<Output = Result<Response, Failure>> {
    Box::pin(async move {
        let guild_id = visit.guild_id();
        let mut page = LogSettingsPage::empty(guild_id);
        let saved = Saved::of(engine, visit);
        match part {
            Part::Display => {
                let zone = visit.timezone(engine).await?;
                page.display = Some(Display::of(&saved.await?, guild_id, &zone));
            }
            Part::Channels => page.channels = Some(Channels::of(&saved.await?, guild_id)),
            Part::Types => page.types = Types::ask(visit, &saved.await?).await,
            Part::Capture => page.capture = Some(Capture::ask(visit).await),
        }
        Ok(render_page(
            request,
            part.template(),
            None,
            "log_settings",
            &page,
        ))
    })
}
