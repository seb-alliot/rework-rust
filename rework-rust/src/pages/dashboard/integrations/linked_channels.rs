//! `/dashboard/{guild_id}/channel-links`: the channels of several servers whose
//! messages go from one to the others. `?new=1` links some, `?link=` opens a
//! link.
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

use crate::common::response::Failure;
use crate::guild::channels::channel_links;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        charts::spark,
        form_choices::{self, Choice, SelectOption},
        member_visit::Visit,
        page_links::link_to,
        route_answers::read_answer,
        translated_texts::{Texts, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/integrations/linked_channels.html";
const PATH: &str = "/channel-links";
const MODULE: &str = "channel_links";

const TEXTS: &[&str] = &[
    "channel_links_add_channel",
    "channel_links_add_member_btn",
    "channel_links_add_member_heading",
    "channel_links_add_server",
    "channel_links_config_tooltip",
    "channel_links_create_btn",
    "channel_links_create_channel_option",
    "channel_links_create_submit",
    "channel_links_empty_desc",
    "channel_links_empty_title",
    "channel_links_err_target_required",
    "channel_links_field_member_mode",
    "channel_links_field_relay_mode",
    "channel_links_generate_invite_btn",
    "channel_links_group_name_label",
    "channel_links_group_name_ph",
    "channel_links_invite_added_topic",
    "channel_links_invite_created_hint",
    "channel_links_invite_manual_hint",
    "channel_links_invite_section_desc",
    "channel_links_invite_section_title",
    "channel_links_last_members_notice",
    "channel_links_load_error",
    "channel_links_load_guilds_error",
    "channel_links_member_paused",
    "channel_links_members_heading",
    "channel_links_modal_create_title",
    "channel_links_no_guilds_desc",
    "channel_links_no_guilds_title",
    "channel_links_option_invite_desc",
    "channel_links_option_invite_title",
    "channel_links_page_desc",
    "channel_links_page_title",
    "channel_links_perm_badge",
    "channel_links_relayed_content_heading",
    "channel_links_remove_member_tooltip",
    "channel_links_select_channel_ph",
    "channel_links_select_guild_ph",
    "channel_links_source_channel_label",
    "channel_links_stats_empty",
    "channel_links_storage_notice_off",
    "channel_links_storage_notice_on",
    "channel_links_targets_hint",
    "channel_links_targets_label",
    "channel_links_this_server",
    "common_cancel",
    "common_delete",
    "common_reason_no_permission",
    "common_save",
    "mp_module_off_title",
    "nav_modules",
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

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    link: Option<String>,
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
}

/// What `pages/dashboard/integrations/linked_channels.html` shows.
#[derive(Serialize)]
struct LinkedChannelsPage {
    may_manage: bool,
    is_off: bool,
    modules: String,
    address: String,
    api: String,
    count: String,
    /// `None` when it can't be read.
    links: Option<Vec<Card>>,
    form: Option<Form>,
    text: Texts,
}

#[derive(Serialize)]
struct Form {
    channels: Vec<Choice>,
    /// `None` when it can't be read.
    servers: Option<Vec<Server>>,
    modes: Vec<SelectOption>,
    written: Vec<SelectOption>,
}

#[derive(Serialize)]
struct Card {
    id: String,
    title: String,
    name: String,
    servers: String,
    is_on: bool,
    is_open: bool,
    members: Vec<Member>,
    /// Removing a channel would remove the link.
    is_smallest: bool,
    traffic: Option<Sent>,
    relays: Vec<Relay>,
    keeps_copies: bool,
    delete_question: String,
    /// Those of the open one; `None` when it can't be read.
    servers_to_add: Option<Vec<Server>>,
    modes: Vec<SelectOption>,
}

#[derive(Serialize)]
struct Member {
    id: String,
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
}

pub async fn linked_channels(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let (shell, links) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Vec<Link>>(channel_links::read(visit.engine(), visit.member.clone())),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let mut page = LinkedChannelsPage {
        may_manage: state.may_configure(MODULE),
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        address: link_to(id, PATH),
        api: format!("/api/dashboard/guilds/{id}{PATH}"),
        count: text_with(
            "channel_links_configured_count",
            &[("count", &links.as_ref().map_or(0, Vec::len).to_string())],
        ),
        links: None,
        form: None,
        text: texts(TEXTS),
    };
    if let Some(links) = links {
        let opened = asked.link.filter(|_| asked.new.is_none());
        let shows_form = asked.new.is_some() && page.may_manage;
        let adds_to_one =
            page.may_manage && links.iter().any(|link| Some(&link.id) == opened.as_ref());
        let mut servers = None;
        if shows_form || adds_to_one {
            servers = servers_managed(&visit).await;
        }
        if shows_form {
            page.form = Some(Form {
                channels: form_choices::writable_channels(&visit)
                    .await
                    .unwrap_or_default(),
                servers: servers.take(),
                modes: modes(BOTH),
                written: written(AS_AUTHOR),
            });
        }
        page.links = Some(
            links
                .into_iter()
                .map(|link| {
                    let is_open = opened.as_ref() == Some(&link.id);
                    let servers = if is_open { servers.take() } else { None };
                    link.shown(is_open, servers)
                })
                .collect(),
        );
    }
    Ok(visit.show(TEMPLATE, &shell, "linked_channels", &page).await)
}

async fn servers_managed(visit: &Visit) -> Option<Vec<Server>> {
    let answer = channel_links::read_other_servers(visit.engine(), visit.member.clone());
    let servers: Vec<Server> = read_answer(answer).await?;
    let named = servers.into_iter().map(|server| Server {
        label: text_with("channel_links_target_channel", &[("server", &server.name)]),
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
    fn shown(self, is_open: bool, servers: Option<Vec<Server>>) -> Card {
        let count = self.members.len();
        let relay = |name, label: &str, is_on| Relay {
            name,
            label: text(label),
            is_on,
        };
        Card {
            title: self
                .name
                .clone()
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| {
                    text_with(
                        "channel_links_group_default_name",
                        &[("count", &count.to_string())],
                    )
                }),
            servers: text_with(
                "channel_links_group_servers_count",
                &[("count", &(self.remote_guild_count + 1).to_string())],
            ),
            relays: vec![
                relay("relayText", "channel_links_relay_text", self.relay_text),
                relay(
                    "relayImages",
                    "channel_links_relay_images",
                    self.relay_images,
                ),
                relay(
                    "relayEmbeds",
                    "channel_links_relay_embeds",
                    self.relay_embeds,
                ),
                relay(
                    "relayReactions",
                    "channel_links_relay_reactions",
                    self.relay_reactions,
                ),
                relay("relayEdits", "channel_links_relay_edits", self.relay_edits),
                relay(
                    "relayDeletes",
                    "channel_links_relay_deletes",
                    self.relay_deletes,
                ),
                relay("relayPins", "channel_links_relay_pins", self.relay_pins),
            ],
            keeps_copies: self.stores_message_map,
            delete_question: format!(
                "{}\n\n{}",
                text("channel_links_delete_modal_title"),
                text("channel_links_delete_modal_desc")
            ),
            members: self
                .members
                .into_iter()
                .map(|member| member.shown(self.stats.as_ref()))
                .collect(),
            traffic: self.stats.as_ref().map(|stats| {
                stats
                    .total
                    .shown("channel_links_stats_summary", spark(&stats.daily))
            }),
            is_smallest: count <= 2,
            name: self.name.unwrap_or_default(),
            id: self.id,
            is_on: self.enabled,
            is_open,
            servers_to_add: servers,
            modes: modes(BOTH),
        }
    }
}

impl Linked {
    fn shown(self, stats: Option<&Traffic>) -> Member {
        let mode = MODES.iter().find(|(mode, ..)| *mode == self.mode);
        Member {
            warnings: self.warnings(),
            traffic: stats
                .and_then(|stats| {
                    stats
                        .channels
                        .get(&format!("{}:{}", self.guild_id, self.channel_id))
                })
                .map(|counts| counts.shown("channel_links_stats_member_tooltip", None)),
            server: if self.is_local {
                text("channel_links_this_server")
            } else {
                self.guild_name
            },
            channel: format!("#{}", self.channel_name),
            arrow: mode.map_or("↔", |(_, _, arrow)| arrow),
            mode: mode.map_or_else(String::new, |(_, name, _)| text(name)),
            modes: modes(&self.mode),
            written: written(&self.relay_mode),
            id: self.id,
            icon_url: self.guild_icon,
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
