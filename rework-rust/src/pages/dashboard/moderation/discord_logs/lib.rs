//! `/dashboard/{guild_id}/logs`: what the staff did, what happened on Discord, what
//! changed in the server and what Discord's AutoMod stopped.
pub mod automod_triggers;
mod feed;
mod page_texts;
mod parts;
mod routes;
mod text_comparison;
mod view_writes;

use runique::{error, http::request::Request as Page, prelude::*};

use self::feed::{
    PATH,
    address::{Address, Asked, Source},
    desk::Desk,
    saved_views::KeptView,
    shown_feed::Feed,
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame::Shell, page_module::PageModule},
    visit::member_visit::{Visit, render_page},
};
use guild_discord_logs::journal::saved_views;
use page_texts::TEXTS;
use tools::{
    forms::htmx_places::page_again,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/moderation/discord_logs.html";

/// What htmx asks for alone.
const PART: &str = "pages/dashboard/moderation/_discord_logs_part.html";

/// Where each source is shown, and the list alone.
const CONTENT_ID: &str = "logs-content";
const FEED_ID: &str = "logs-feed";

const TRANSCRIPTS: &str = "transcripts";
const TRANSCRIPTS_PATH: &str = "/logs/transcripts";
const SETTINGS_PATH: &str = "/logs/settings";

/// What `pages/dashboard/moderation/discord_logs.html` shows.
#[derive(Serialize)]
struct DiscordLogsPage<'a> {
    is_off: bool,
    module: &'a PageModule,
    address: String,
    sources: Vec<SourceChoice>,
    source: &'static str,
    /// For who may change them.
    settings: Option<String>,
    feed: Option<Feed>,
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
    render_page(request, PART, None, "logs", &part)
}

fn source_choices() -> Vec<SourceChoice> {
    [
        (Source::Staff.key(), "lgj_source_staff"),
        (Source::Discord.key(), "lgj_source_discord"),
        (Source::Changes.key(), "lgj_source_audit"),
        (Source::Automod.key(), "lgj_source_automod"),
        (TRANSCRIPTS, "lgj_source_transcripts"),
    ]
    .into_iter()
    .map(|(value, label)| SourceChoice {
        value,
        label: text(label),
    })
    .collect()
}

pub async fn discord_logs(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let guild_id = visit.guild_id();
    let tab = request.get_path("tab");
    match tab {
        // The settings had a tab here.
        Some("config") => {
            return Ok(Redirect::to(&link_to(guild_id, SETTINGS_PATH)).into_response());
        }
        Some(tab) if !matches!(tab, "audit" | "automod") => {
            return Ok(StatusCode::NOT_FOUND.into_response());
        }
        _ => {}
    }
    let asked: Asked = request.query().unwrap_or_default();
    if asked.src == TRANSCRIPTS {
        return Ok(Redirect::to(&link_to(guild_id, TRANSCRIPTS_PATH)).into_response());
    }
    let Some((shell, desk)) = Desk::open(&engine, &visit, &request).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let mut address = asked.address(tab);
    if !asked.view.is_empty() {
        let found = saved_views::shared(desk.db, guild_id, &asked.view).await?;
        match found {
            Some(view) => address = KeptView::of(view, &desk.clock).address(),
            None => {
                error!(request.notices => text("lgj_view_not_found"));
            }
        }
    }
    show(&desk, shell.as_ref(), request, address, &asked.entry).await
}

async fn show(
    desk: &Desk<'_>,
    shell: Option<&Shell>,
    request: Page,
    address: Address,
    opened: &str,
) -> Result<Response, Failure> {
    let guild_id = desk.guild_id();
    let source = address.view.source.key();
    let feed = if desk.is_off {
        None
    } else {
        Some(desk.feed(address, opened).await?)
    };
    let target = request.headers.get("hx-target");
    let is_for = |id: &str| target.is_some_and(|target| target.as_bytes() == id.as_bytes());
    if is_for(FEED_ID) {
        return Ok(show_part(request, "feed", feed));
    }
    if is_for(CONTENT_ID) {
        return Ok(show_part(request, "page", feed));
    }
    if shell.is_none() {
        return Ok(page_again());
    }
    let page = DiscordLogsPage {
        is_off: desk.is_off,
        module: &desk.module,
        address: link_to(guild_id, PATH),
        sources: source_choices(),
        source,
        settings: desk.may_configure.then(|| link_to(guild_id, SETTINGS_PATH)),
        feed,
        text: kept_texts(TEXTS),
    };
    Ok(render_page(request, TEMPLATE, shell, "logs", &page))
}
