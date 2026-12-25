//! What is followed, network by network.
use runique::prelude::{serde_json::Value, *};

use super::{PATH, networks::Network};
use base::common::writing::format::is_discord_id;
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_social_follows as social_follows;
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::Choice,
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

/// What a network's follows have in common; `rest` holds the others, by the
/// name the bot gives them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Follow {
    pub(super) id: String,
    pub(super) discord_channel_id: Option<String>,
    mention: Option<String>,
    #[serde(flatten)]
    rest: HashMap<String, Value>,
}

#[derive(Serialize)]
pub(super) struct List {
    title: String,
    note: Option<String>,
    empty: String,
    pub(super) new: String,
    pub(super) icon: Option<&'static str>,
    /// Said when one is removed, while it can be cancelled.
    unfollowed: String,
    follows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    id: String,
    name: String,
    href: String,
    details: String,
    /// Only Twitch says it.
    live: Option<Live>,
}

#[derive(Serialize)]
struct Live {
    is_on: bool,
    label: String,
}

/// Where the follows of `network` are written.
pub(super) fn follows_address(visit: &Visit, network: &Network) -> String {
    format!(
        "{}/{}/follows",
        link_to(visit.guild_id(), PATH),
        network.name
    )
}

/// `None` when they can't be read.
pub(super) async fn follows_of(visit: &Visit, network: &Network) -> Option<Vec<Follow>> {
    let read = social_follows::read(visit.engine(), visit.member.clone());
    let follows = read_answer::<HashMap<String, Vec<Follow>>>(read).await;
    follows.map(|mut follows| follows.remove(network.name).unwrap_or_default())
}

impl Follow {
    pub(super) fn text(&self, field: &str) -> String {
        self.rest
            .get(field)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    }

    pub(super) fn is_on(&self, field: &str) -> bool {
        self.rest
            .get(field)
            .and_then(Value::as_bool)
            .unwrap_or_default()
    }

    /// As Discord writes it; the oldest follows hold only the role's id.
    pub(super) fn mention(&self) -> Option<String> {
        let mention = self.mention.as_deref()?.trim();
        if is_discord_id(mention) {
            return Some(role_mention(mention));
        }
        (!mention.is_empty()).then(|| mention.to_string())
    }
}

fn role_mention(id: &str) -> String {
    format!("<@&{id}>")
}

/// Whom an announcement can call, by what the bot writes to call them.
pub(super) fn mentions(roles: Vec<Choice>) -> Vec<Choice> {
    let everyone = ["@everyone", "@here"].map(|name| Choice {
        id: name.to_string(),
        name: name.to_string(),
    });
    let roles = roles.into_iter().map(|role| Choice {
        id: role_mention(&role.id),
        name: role.name,
    });
    everyone.into_iter().chain(roles).collect()
}

/// The network shown, and what Discord says of the server.
pub(super) struct Known<'a> {
    pub(super) network: &'a Network,
    pub(super) channels: Vec<Choice>,
    pub(super) mentions: Vec<Choice>,
}

impl<'a> Known<'a> {
    pub(super) async fn of(visit: &Visit, network: &'a Network) -> Self {
        let (channels, roles) = tokio::join!(
            server_choices::writable_channels(visit),
            server_choices::roles(visit)
        );
        Self {
            network,
            channels: channels.unwrap_or_default(),
            mentions: mentions(roles.unwrap_or_default()),
        }
    }

    pub(super) fn list(&self, follows: &[Follow]) -> List {
        let network = self.network;
        List {
            title: text_with(network.list, &[("n", &follows.len().to_string())]),
            note: network.note.map(text),
            empty: text(network.empty),
            new: text(network.new),
            icon: network.logo,
            unfollowed: text(network.unfollowed),
            follows: follows.iter().map(|follow| self.row(follow)).collect(),
        }
    }

    fn row(&self, follow: &Follow) -> Row {
        let (name, href) = self.network.name_and_page(follow);
        Row {
            id: follow.id.clone(),
            name,
            href,
            details: self.details(follow),
            live: (self.network.name == "twitch").then(|| {
                let is_on = follow.is_on("isLive");
                Live {
                    is_on,
                    label: text(if is_on {
                        "social_status_live"
                    } else {
                        "social_status_offline"
                    }),
                }
            }),
        }
    }
}
