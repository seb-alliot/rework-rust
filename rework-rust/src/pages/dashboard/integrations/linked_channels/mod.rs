//! `/dashboard/{guild_id}/channel-links`: the channels of several servers whose
//! messages go from one to the others. Htmx asks the same address for a window:
//! `?new=1` links some, `?link=` sets a link. The bot writes them all: it keeps the links in memory, and what they need on
//! Discord is its own.
mod writes;

use runique::{http::request::Request as Page, prelude::*};

use crate::common::response::Failure;
use crate::formulaires::linked_channels::CREATED;
use crate::guild::channels::channel_links;
use crate::pages::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        charts::spark,
        form_choices::{self, Choice, SelectOption},
        htmx_forms::is_from_htmx,
        member_visit::{Visit, render_page},
        page_links::link_to,
        route_answers::read_answer,
        translated_texts::{Texts, number, text, text_with, texts},
    },
};
pub use writes::{add_member, change_member, invite, remove, remove_member, save, switch, tie};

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

const BOTH: &str = "BOTH";
/// What a channel does in its link: the bot's name, the text, how it is drawn.
const MODES: [(&str, &str, &str); 3] = [
    (BOTH, "channel_links_member_mode_both", "↔"),
    ("SEND_ONLY", "channel_links_member_mode_send", "→"),
    ("RECEIVE_ONLY", "channel_links_member_mode_receive", "←"),
];

const AS_AUTHOR: &str = "WEBHOOK";
/// How a message is written in the other channels.
const WRITTEN: [(&str, &str); 2] = [
    (AS_AUTHOR, "channel_links_mode_webhook"),
    ("EMBED", "channel_links_mode_embed"),
];

#[derive(Serialize)]
struct Invite {
    url: String,
    /// The bot wrote it in the description of the channels.
    is_in_topics: bool,
}

/// A link, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Link {
    id: String,
    name: Option<String>,
    enabled: bool,
    relay_text: bool,
    relay_images: bool,
    relay_embeds: bool,
    relay_reactions: bool,
    relay_edits: bool,
    relay_deletes: bool,
    relay_pins: bool,
    /// The bot keeps which copy goes with which message.
    stores_message_map: bool,
    members: Vec<Linked>,
    remote_guild_count: usize,
    /// The last thirty days, `None` when nothing went through.
    stats: Option<Traffic>,
}

/// A channel of a link.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Linked {
    id: String,
    guild_id: String,
    guild_name: String,
    guild_icon: Option<String>,
    channel_id: String,
    channel_name: String,
    mode: String,
    relay_mode: String,
    enabled: bool,
    is_local: bool,
    #[serde(default)]
    missing_bot_permissions: Vec<String>,
    #[serde(default)]
    missing_everyone_permissions: Vec<String>,
    #[serde(default)]
    channel_missing: bool,
}

#[derive(Deserialize)]
struct Traffic {
    #[serde(flatten)]
    total: Counts,
    daily: Vec<f64>,
    /// By `{guild_id}:{channel_id}`.
    channels: HashMap<String, Counts>,
}

#[derive(Deserialize)]
struct Counts {
    sent: i64,
    received: i64,
    failed: i64,
}

/// A server the member manages and the bot is in, this one included.
#[derive(Deserialize, Serialize)]
struct Server {
    id: String,
    name: String,
    icon: Option<String>,
    channels: Vec<Choice>,
    /// Names the server in the label of its field.
    #[serde(default)]
    label: String,
    #[serde(default)]
    count: String,
}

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

/// What a form of a window is answered, with the list as it is now:
/// `pages/dashboard/integrations/_linked_channels_answer.html`.
#[derive(Default, Serialize)]
struct Answer {
    /// Said under the title of the page.
    said: Option<String>,
    /// The link of the window, as it is now.
    config: Option<Config>,
    closes_window: bool,
    /// To this server, made with a new link.
    server_invite: Option<String>,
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

/// A link of the list.
#[derive(Serialize)]
struct Card {
    id: String,
    title: String,
    servers: String,
    is_on: bool,
    members: Vec<Member>,
    traffic: Option<Sent>,
    relays: Vec<Relay>,
    delete_question: String,
}

/// The settings of a link.
#[derive(Serialize)]
struct Config {
    id: String,
    /// Where its forms are sent.
    address: String,
    name: String,
    members: Vec<Member>,
    /// Removing a channel would remove the link.
    is_smallest: bool,
    relays: Vec<Relay>,
    keeps_copies: bool,
    /// Those a channel can be added from; `None` when it can't be read.
    servers: Option<Vec<Server>>,
    modes: Vec<SelectOption>,
    /// The channel being added stays as the member left it.
    keeps_addition: bool,
}

#[derive(Serialize)]
struct Member {
    id: String,
    /// Its server and its channel, for those that can be added.
    place: String,
    server: String,
    icon_url: Option<String>,
    channel: String,
    arrow: &'static str,
    mode: String,
    is_on: bool,
    traffic: Option<Sent>,
    warnings: Vec<String>,
    modes: Vec<SelectOption>,
    written: Vec<SelectOption>,
}

#[derive(Serialize)]
struct Sent {
    text: String,
    detail: String,
    failed: Option<String>,
    curve: Option<String>,
}

#[derive(Serialize)]
struct Relay {
    name: &'static str,
    label: String,
    is_on: bool,
    /// The list tells it.
    is_told: bool,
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
    let mut written = written(AS_AUTHOR);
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

/// The only ones the list tells.
const TOLD_RELAYS: [&str; 4] = ["relayText", "relayImages", "relayEdits", "relayDeletes"];

fn modes(picked: &str) -> Vec<SelectOption> {
    MODES
        .iter()
        .map(|(mode, name, _)| SelectOption::of(mode, name, *mode == picked))
        .collect()
}

fn written(picked: &str) -> Vec<SelectOption> {
    WRITTEN
        .iter()
        .map(|(mode, name)| SelectOption::of(mode, name, *mode == picked))
        .collect()
}

impl Link {
    fn relays(&self) -> Vec<Relay> {
        [
            ("relayText", "channel_links_relay_text", self.relay_text),
            (
                "relayImages",
                "channel_links_relay_images",
                self.relay_images,
            ),
            (
                "relayEmbeds",
                "channel_links_relay_embeds",
                self.relay_embeds,
            ),
            (
                "relayReactions",
                "channel_links_relay_reactions",
                self.relay_reactions,
            ),
            ("relayEdits", "channel_links_relay_edits", self.relay_edits),
            (
                "relayDeletes",
                "channel_links_relay_deletes",
                self.relay_deletes,
            ),
            ("relayPins", "channel_links_relay_pins", self.relay_pins),
        ]
        .into_iter()
        .map(|(name, label, is_on)| Relay {
            name,
            label: text(label),
            is_on,
            is_told: TOLD_RELAYS.contains(&name),
        })
        .collect()
    }

    fn members(&self) -> Vec<Member> {
        let stats = self.stats.as_ref();
        self.members
            .iter()
            .map(|member| member.shown(stats))
            .collect()
    }

    fn card(&self) -> Card {
        let named = self.name.clone().filter(|name| !name.is_empty());
        Card {
            id: self.id.clone(),
            title: named.unwrap_or_else(|| {
                text_with(
                    "channel_links_group_default_name",
                    &[("count", &self.members.len().to_string())],
                )
            }),
            servers: text_with(
                "channel_links_group_servers_count",
                &[("count", &(self.remote_guild_count + 1).to_string())],
            ),
            is_on: self.enabled,
            members: self.members(),
            traffic: self.stats.as_ref().map(|stats| {
                stats
                    .total
                    .shown("channel_links_stats_summary", spark(&stats.daily))
            }),
            relays: self.relays(),
            delete_question: format!(
                "{}\n\n{}",
                text("channel_links_delete_modal_title"),
                text("channel_links_delete_modal_desc")
            ),
        }
    }

    async fn config(&self, visit: &Visit) -> Config {
        Config {
            id: self.id.clone(),
            address: format!("{}/{}", link_to(visit.guild_id(), PATH), self.id),
            name: self.name.clone().unwrap_or_default(),
            members: self.members(),
            is_smallest: self.members.len() <= 2,
            relays: self.relays(),
            keeps_copies: self.stores_message_map,
            servers: servers_managed(visit).await,
            modes: modes(BOTH),
            keeps_addition: false,
        }
    }
}

impl Linked {
    fn shown(&self, stats: Option<&Traffic>) -> Member {
        let mode = MODES.iter().find(|(mode, ..)| *mode == self.mode);
        let place = format!("{}:{}", self.guild_id, self.channel_id);
        Member {
            warnings: self.warnings(),
            traffic: stats
                .and_then(|stats| stats.channels.get(&place))
                .map(|counts| counts.shown("channel_links_stats_member_tooltip", None)),
            server: if self.is_local {
                text("channel_links_this_server")
            } else {
                self.guild_name.clone()
            },
            channel: format!("#{}", self.channel_name),
            arrow: mode.map_or("↔", |(_, _, arrow)| arrow),
            mode: mode.map_or_else(String::new, |(_, name, _)| text(name)),
            modes: modes(&self.mode),
            written: written(&self.relay_mode),
            id: self.id.clone(),
            place,
            icon_url: self.guild_icon.clone(),
            is_on: self.enabled,
        }
    }

    /// What Discord refuses there, everything at once.
    fn warnings(&self) -> Vec<String> {
        if self.channel_missing {
            return vec![text("channel_links_perm_channel_missing")];
        }
        [
            (
                "channel_links_perm_missing_everyone",
                &self.missing_everyone_permissions,
            ),
            (
                "channel_links_perm_missing_bot",
                &self.missing_bot_permissions,
            ),
        ]
        .into_iter()
        .filter(|(_, missing)| !missing.is_empty())
        .map(|(name, missing)| text_with(name, &[("perms", &missing.join(", "))]))
        .collect()
    }
}

impl Counts {
    /// `name`: the text that tells them in full.
    fn shown(&self, name: &str, curve: Option<String>) -> Sent {
        let (sent, received, failed) = (
            number(self.sent),
            number(self.received),
            number(self.failed),
        );
        Sent {
            detail: text_with(
                name,
                &[
                    ("sent", &sent),
                    ("received", &received),
                    ("failed", &failed),
                ],
            ),
            text: format!("↑{sent} ↓{received}"),
            failed: (self.failed > 0)
                .then(|| text_with("channel_links_stats_failed", &[("count", &failed)])),
            curve,
        }
    }
}
