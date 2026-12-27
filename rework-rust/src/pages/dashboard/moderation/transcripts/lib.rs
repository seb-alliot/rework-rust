//! `/dashboard/{guild_id}/logs/transcripts`: the transcripts of the server, of messages,
//! of tickets and of logs, and `/t/{token}`, the link that shares one. The bot keeps
//! them and writes them.
mod batch_edits;
mod bot_answers;
mod creation;
mod desk;
mod entries;
mod export;
mod list;
mod page_texts;
mod routes;
mod server_names;
mod shared_link;
mod viewer;
mod writes;

use runique::{http::request::Request as Page, prelude::*};

use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::{Visit, render_page},
};
use desk::Desk;
use list::{Filters, ShownList};
use page_texts::TEXTS;
use tools::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/moderation/transcripts.html";

/// What htmx asks for alone.
const PART: &str = "pages/dashboard/moderation/_transcripts_part.html";

const MODULE: &str = "logs";
/// The page of the menu this one belongs to.
const LOGS_PATH: &str = "/logs";
const PATH: &str = "/logs/transcripts";
const SETTINGS_PATH: &str = "/logs/settings";

/// Where `logs_source_switch` puts each source.
const CONTENT_ID: &str = "logs-content";

/// The one of the sources this page shows.
const SOURCE: &str = "transcripts";

/// What `pages/dashboard/moderation/transcripts.html` shows.
#[derive(Serialize)]
struct TranscriptsPage {
    is_off: bool,
    module: PageModule,
    /// That of the logs, which answers with the other sources.
    address: String,
    sources: Vec<SourceChoice>,
    source: &'static str,
    /// For who may change them.
    settings: Option<String>,
    list: Option<ShownList>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct SourceChoice {
    value: &'static str,
    label: String,
}

/// One of the parts of the page, by the name of what it is.
#[derive(Serialize)]
struct Part<T> {
    kind: &'static str,
    content: T,
    text: &'static Texts,
}

fn show_part<T: Serialize>(request: Page, kind: &'static str, content: T) -> Response {
    let part = Part {
        kind,
        content,
        text: kept_texts(TEXTS),
    };
    render_page(request, PART, None, "transcripts", &part)
}

fn source_choices() -> Vec<SourceChoice> {
    [
        ("staff", "lgj_source_staff"),
        ("discord", "lgj_source_discord"),
        ("audit", "lgj_source_audit"),
        ("automod", "lgj_source_automod"),
        (SOURCE, "lgj_source_transcripts"),
    ]
    .into_iter()
    .map(|(value, label)| SourceChoice {
        value,
        label: text(label),
    })
    .collect()
}

/// `GET /logs/transcripts`
pub async fn transcripts(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let guild_id = visit.guild_id();
    let (framed, desk) = tokio::join!(
        page_frame::load(&engine, &visit.member, LOGS_PATH),
        Desk::open(&engine, &visit),
    );
    let Some((shell, overview)) = framed? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let desk = desk?;
    let is_off = overview.is_off(MODULE);
    let list = if is_off {
        None
    } else {
        Some(ShownList::ask(&desk, &Filters::default()).await)
    };
    let target = request.headers.get("hx-target");
    if target.is_some_and(|target| target.as_bytes() == CONTENT_ID.as_bytes()) {
        return Ok(as_source(show_part(request, "page", list), guild_id));
    }
    let may_configure = visit.member.access.can_manage_settings()
        || overview.may_configure(MODULE)
        || overview.may_configure("settings");
    let page = TranscriptsPage {
        is_off,
        module: PageModule::of(&overview, guild_id, MODULE, PATH),
        address: link_to(guild_id, LOGS_PATH),
        sources: source_choices(),
        source: SOURCE,
        settings: may_configure.then(|| link_to(guild_id, SETTINGS_PATH)),
        list,
        text: kept_texts(TEXTS),
    };
    Ok(render_page(
        request,
        TEMPLATE,
        Some(&shell),
        "transcripts",
        &page,
    ))
}

/// `content` for the switch of the sources: the browser shows the address of this page
/// rather than the one that led to it.
fn as_source(mut content: Response, guild_id: &str) -> Response {
    if let Ok(address) = HeaderValue::from_str(&link_to(guild_id, PATH)) {
        content.headers_mut().insert("hx-push-url", address);
    }
    content
}
