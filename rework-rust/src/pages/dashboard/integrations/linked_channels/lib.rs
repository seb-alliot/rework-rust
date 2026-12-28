//! `/dashboard/{guild_id}/channel-links`: the channels of several servers whose
//! messages go from one to the others. Htmx asks the same address for a window:
//! `?new=1` links some, `?link=` sets a link. The bot writes them
//! all: it keeps the links in memory, and what they need on Discord is its own.
mod bot_answers;
mod links;
mod routes;
mod texts;
mod writes;

use runique::{http::request::Request as Page, prelude::*};

use base_web::response::Failure;
use bot_answers::{Answer, Invite, Link, Server};
use dashboard_frame::{
    layout::{
        page_frame::{self, Shell},
        page_module::PageModule,
    },
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use forms_linked_channels::CREATED;
use guild_channels::bridges::channel_links;
use links::{AS_AUTHOR, BOTH, Card, Config, modes, sender_name_options};
use texts::{TEXTS, WINDOW_TEXTS};
use tools::{
    answers::route_answers::read_answer,
    forms::{
        form_choices::{Choice, SelectOption},
        htmx_forms::is_from_htmx,
    },
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

pub use routes::routes;
pub use writes::{
    add_member, change_member, invite, link_channels, remove, remove_member, save, switch,
};

const TEMPLATE: &str = "pages/dashboard/integrations/linked_channels.html";

/// What the forms change, for htmx.
const PART: &str = "pages/dashboard/integrations/_linked_channels_content.html";

/// What opens over the page, for htmx.
const WINDOW: &str = "pages/dashboard/integrations/_link_window.html";

/// What they read the page under.
const NAME: &str = "linked_channels";

/// What the windows read theirs under.
const WINDOW_NAME: &str = "window";

const PATH: &str = "/channel-links";

const MODULE: &str = "channel_links";

/// What `pages/dashboard/integrations/_linked_channels_content.html` shows.
#[derive(Serialize)]
struct LinkedChannelsPage {
    may_manage: bool,
    is_off: bool,
    module: PageModule,
    address: String,
    count: String,
    /// `None` when it can't be read.
    links: Option<Vec<Card>>,
    /// Drawn beside what the form asked for, in place of the one of the page.
    is_beside: bool,
    text: &'static Texts,
}

/// What `pages/dashboard/integrations/_link_window.html` shows: one of both.
#[derive(Default, Serialize)]
struct Window {
    form: Option<Form>,
    config: Option<Config>,
    text: Option<&'static Texts>,
}

#[derive(Serialize)]
struct Form {
    /// Where it is sent.
    address: String,
    channels: Vec<Choice>,
    /// `None` when it can't be read.
    servers: Option<Vec<Server>>,
    modes: Vec<SelectOption>,
    written: Vec<SelectOption>,
    /// In place of a channel, for the bot to create one.
    created: &'static str,
    here: String,
}

pub async fn linked_channels(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let is_part = is_from_htmx(&request.headers);
    if is_part && request.get_query("new").is_some() {
        return new_link(&engine, &visit, request).await;
    }
    let link = request.get_query("link").map(str::to_string);
    if let Some(link) = link.filter(|_| is_part) {
        return configured(&engine, &visit, request, &link).await;
    }
    let Some((shell, page, _)) = load(&engine, &visit, &request.headers).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(request, template, shell.as_ref(), NAME, &page))
}

/// The window that links channels.
async fn new_link(engine: &AEngine, visit: &Visit, request: Page) -> Result<Response, Failure> {
    let (state, channels, servers) = tokio::join!(
        page_frame::load_state(engine, &visit.member),
        server_choices::writable_channels(visit),
        servers_managed(visit)
    );
    let Some(state) = state? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    check_may_manage(state.may_configure(MODULE))?;
    let mut written = sender_name_options(AS_AUTHOR);
    for option in &mut written {
        if option.value == AS_AUTHOR {
            option.label = text("channel_links_mode_webhook_mirror");
        }
    }
    let form = Form {
        address: link_to(visit.guild_id(), PATH),
        channels: channels.unwrap_or_default(),
        servers,
        modes: modes(BOTH),
        written,
        created: CREATED,
        here: visit.guild_id().to_string(),
    };
    let window = Window {
        form: Some(form),
        text: Some(kept_texts(WINDOW_TEXTS)),
        ..Window::default()
    };
    Ok(render_page(request, WINDOW, None, WINDOW_NAME, &window))
}

/// The window that sets the link `id`.
async fn configured(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    id: &str,
) -> Result<Response, Failure> {
    let Some((_, page, links)) = load(engine, visit, &request.headers).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    check_may_manage(page.may_manage)?;
    let link = links.iter().find(|link| link.id == id);
    let Some(link) = link else {
        let why = text("channel_links_load_error");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let window = Window {
        config: Some(link.config(visit).await),
        text: Some(kept_texts(WINDOW_TEXTS)),
        ..Window::default()
    };
    Ok(render_page(request, WINDOW, None, WINDOW_NAME, &window))
}

fn check_may_manage(may_manage: bool) -> Result<(), Failure> {
    if may_manage {
        return Ok(());
    }
    let why = text("common_reason_no_permission");
    Err(Failure::refused(StatusCode::FORBIDDEN, &why))
}

/// The page and the links it shows; `None` for a server the database doesn't know.
async fn load(
    engine: &AEngine,
    visit: &Visit,
    headers: &HeaderMap,
) -> Result<Option<(Option<Shell>, LinkedChannelsPage, Vec<Link>)>, Failure> {
    let (shell, links) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, headers),
        read_answer::<Vec<Link>>(channel_links::read(visit.engine(), visit.member.clone())),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let id = visit.guild_id();
    let page = LinkedChannelsPage {
        may_manage: state.may_configure(MODULE),
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
        address: link_to(id, PATH),
        count: text_with(
            "channel_links_configured_count",
            &[("count", &links.as_ref().map_or(0, Vec::len).to_string())],
        ),
        links: links
            .as_ref()
            .map(|links| links.iter().map(Link::card).collect()),
        is_beside: false,
        text: kept_texts(TEXTS),
    };
    Ok(Some((shell, page, links.unwrap_or_default())))
}

async fn servers_managed(visit: &Visit) -> Option<Vec<Server>> {
    let answer = channel_links::read_other_servers(visit.engine(), visit.member.clone());
    let servers: Vec<Server> = read_answer(answer).await?;
    let named = servers.into_iter().map(|server| Server {
        label: text_with("channel_links_target_channel", &[("server", &server.name)]),
        count: text_with(
            "channel_links_guild_channel_count",
            &[("count", &server.channels.len().to_string())],
        ),
        channels: server
            .channels
            .into_iter()
            .map(|channel| Choice {
                name: format!("#{}", channel.name),
                ..channel
            })
            .collect(),
        ..server
    });
    Some(named.collect())
}
