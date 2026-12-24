//! `/dashboard/{guild_id}/channel-links`: the channels of several servers whose
//! messages go from one to the others. Htmx asks the same address for a window:
//! `?new=1` links some, `?link=` sets a link. The bot writes them all: it keeps the links in memory, and what they need on
//! Discord is its own.
mod bot_answers;
mod links;
mod routes;
mod writes;

use runique::{http::request::Request as Page, prelude::*};

use base::common::web::response::Failure;
use bot_answers::{Answer, Invite, Link, Server};
use formulaires::linked_channels::CREATED;
use guild_channels::bridges::channel_links;
use links::{AS_AUTHOR, BOTH, Card, Config, modes, sender_name_options};
use pages_core::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        answers::route_answers::read_answer,
        forms::{
            form_choices::{self, Choice, SelectOption},
            htmx_forms::is_from_htmx,
        },
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, text, text_with, texts},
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

const TEXTS: &[&str] = &[
    "channel_links_config_tooltip",
    "channel_links_create_btn",
    "channel_links_empty_desc",
    "channel_links_empty_title",
    "channel_links_load_error",
    "channel_links_member_paused",
    "channel_links_page_desc",
    "channel_links_page_title",
    "channel_links_perm_badge",
    "channel_links_stats_empty",
    "common_delete",
    "common_reason_no_permission",
    "common_refresh",
    "mp_module_off_title",
    "nav_modules",
];

/// Those of the windows.
const WINDOW_TEXTS: &[&str] = &[
    "channel_links_add_channel",
    "channel_links_add_member_btn",
    "channel_links_add_member_heading",
    "channel_links_add_server",
    "channel_links_create_channel_option",
    "channel_links_create_submit",
    "channel_links_field_member_mode",
    "channel_links_field_relay_mode",
    "channel_links_generate_invite_btn",
    "channel_links_group_name_label",
    "channel_links_group_name_ph",
    "channel_links_invite_added_topic",
    "channel_links_invite_created_badge",
    "channel_links_invite_created_hint",
    "channel_links_invite_generated",
    "channel_links_invite_manual_hint",
    "channel_links_invite_section_desc",
    "channel_links_invite_section_title",
    "channel_links_last_members_notice",
    "channel_links_link_copied",
    "channel_links_load_guilds_error",
    "channel_links_members_heading",
    "channel_links_modal_config_title",
    "channel_links_modal_create_title",
    "channel_links_new_channel_tag",
    "channel_links_no_guilds_desc",
    "channel_links_no_guilds_title",
    "channel_links_option_invite_desc",
    "channel_links_option_invite_title",
    "channel_links_relayed_content_heading",
    "channel_links_remove_member_tooltip",
    "channel_links_select_channel_ph",
    "channel_links_select_guild_ph",
    "channel_links_source_channel_label",
    "channel_links_storage_notice_off",
    "channel_links_storage_notice_on",
    "channel_links_targets_hint",
    "channel_links_targets_label",
    "common_close",
    "common_copy",
    "common_reason_fill_field",
    "common_reason_pick_channel",
    "common_reason_select_one",
    "common_save",
];

/// What `pages/dashboard/integrations/_linked_channels_content.html` shows.
#[derive(Serialize)]
struct LinkedChannelsPage {
    may_manage: bool,
    is_off: bool,
    modules: String,
    address: String,
    count: String,
    /// `None` when it can't be read.
    links: Option<Vec<Card>>,
    /// Drawn beside what the form asked for, in place of the one of the page.
    is_beside: bool,
    text: Texts,
}

/// What `pages/dashboard/integrations/_link_window.html` shows: one of both.
#[derive(Default, Serialize)]
struct Window {
    form: Option<Form>,
    config: Option<Config>,
    text: Texts,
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
    let Some((shell, page, _)) = load(&engine, &visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (template, shell) = if is_part {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, NAME, &page))
}

/// The window that links channels.
async fn new_link(engine: &AEngine, visit: &Visit, request: Page) -> Result<Response, Failure> {
    let Some((_, state)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    check_may_manage(state.may_configure(MODULE))?;
    let (channels, servers) = tokio::join!(
        form_choices::writable_channels(visit),
        servers_managed(visit)
    );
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
        text: texts(WINDOW_TEXTS),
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
    let Some((_, page, links)) = load(engine, visit).await? else {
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
        text: texts(WINDOW_TEXTS),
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
) -> Result<Option<(Shell, LinkedChannelsPage, Vec<Link>)>, Failure> {
    let (shell, links) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Vec<Link>>(channel_links::read(visit.engine(), visit.member.clone())),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let id = visit.guild_id();
    let page = LinkedChannelsPage {
        may_manage: state.may_configure(MODULE),
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        address: link_to(id, PATH),
        count: text_with(
            "channel_links_configured_count",
            &[("count", &links.as_ref().map_or(0, Vec::len).to_string())],
        ),
        links: links
            .as_ref()
            .map(|links| links.iter().map(Link::card).collect()),
        is_beside: false,
        text: texts(TEXTS),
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
