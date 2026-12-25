//! The links in the list, and the one being set.
use runique::prelude::*;

use super::{
    PATH,
    bot_answers::{Counts, Link, Linked, Server, TOLD_RELAYS, Traffic},
    servers_managed,
};
use dashboard_frame::visit::member_visit::Visit;
use tools::{
    figures::charts::spark,
    forms::form_choices::SelectOption,
    page::page_links::link_to,
    writing::translated_texts::{number, text, text_with},
};

pub(super) const BOTH: &str = "BOTH";

/// What a channel does in its link: the bot's name, the text, how it is drawn.
const MODES: [(&str, &str, &str); 3] = [
    (BOTH, "channel_links_member_mode_both", "↔"),
    ("SEND_ONLY", "channel_links_member_mode_send", "→"),
    ("RECEIVE_ONLY", "channel_links_member_mode_receive", "←"),
];

pub(super) const AS_AUTHOR: &str = "WEBHOOK";

/// How a message is written in the other channels.
const WRITTEN: [(&str, &str); 2] = [
    (AS_AUTHOR, "channel_links_mode_webhook"),
    ("EMBED", "channel_links_mode_embed"),
];

/// A link of the list.
#[derive(Serialize)]
pub(super) struct Card {
    pub(super) id: String,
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
pub(super) struct Config {
    pub(super) id: String,
    /// Where its forms are sent.
    address: String,
    pub(super) name: String,
    members: Vec<Member>,
    /// Removing a channel would remove the link.
    is_smallest: bool,
    relays: Vec<Relay>,
    keeps_copies: bool,
    /// Those a channel can be added from; `None` when it can't be read.
    servers: Option<Vec<Server>>,
    modes: Vec<SelectOption>,
    /// The channel being added stays as the member left it.
    pub(super) keeps_addition: bool,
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

pub(super) fn modes(picked: &str) -> Vec<SelectOption> {
    MODES
        .iter()
        .map(|(mode, name, _)| SelectOption::of(mode, name, *mode == picked))
        .collect()
}

pub(super) fn sender_name_options(picked: &str) -> Vec<SelectOption> {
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

    pub(super) fn card(&self) -> Card {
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

    pub(super) async fn config(&self, visit: &Visit) -> Config {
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
            written: sender_name_options(&self.relay_mode),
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
