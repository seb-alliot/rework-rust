//! What the bot answers about the linked channels.
use runique::prelude::*;

use super::links::Config;
use pages_core::dashboard::shared::{
    forms::form_choices::Choice, writing::translated_texts::Texts,
};

#[derive(Serialize)]
pub(super) struct Invite {
    pub(super) url: String,
    /// The bot wrote it in the description of the channels.
    pub(super) is_in_topics: bool,
}

/// A link, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Link {
    pub(super) id: String,
    pub(super) name: Option<String>,
    pub(super) enabled: bool,
    pub(super) relay_text: bool,
    pub(super) relay_images: bool,
    pub(super) relay_embeds: bool,
    pub(super) relay_reactions: bool,
    pub(super) relay_edits: bool,
    pub(super) relay_deletes: bool,
    pub(super) relay_pins: bool,
    /// The bot keeps which copy goes with which message.
    pub(super) stores_message_map: bool,
    pub(super) members: Vec<Linked>,
    pub(super) remote_guild_count: usize,
    /// The last thirty days, `None` when nothing went through.
    pub(super) stats: Option<Traffic>,
}

/// A channel of a link.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Linked {
    pub(super) id: String,
    pub(super) guild_id: String,
    pub(super) guild_name: String,
    pub(super) guild_icon: Option<String>,
    pub(super) channel_id: String,
    pub(super) channel_name: String,
    pub(super) mode: String,
    pub(super) relay_mode: String,
    pub(super) enabled: bool,
    pub(super) is_local: bool,
    #[serde(default)]
    pub(super) missing_bot_permissions: Vec<String>,
    #[serde(default)]
    pub(super) missing_everyone_permissions: Vec<String>,
    #[serde(default)]
    pub(super) channel_missing: bool,
}

#[derive(Deserialize)]
pub(super) struct Traffic {
    #[serde(flatten)]
    pub(super) total: Counts,
    pub(super) daily: Vec<f64>,
    /// By `{guild_id}:{channel_id}`.
    pub(super) channels: HashMap<String, Counts>,
}

#[derive(Deserialize)]
pub(super) struct Counts {
    pub(super) sent: i64,
    pub(super) received: i64,
    pub(super) failed: i64,
}

/// A server the member manages and the bot is in, this one included.
#[derive(Deserialize, Serialize)]
pub(super) struct Server {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) icon: Option<String>,
    pub(super) channels: Vec<Choice>,
    /// Names the server in the label of its field.
    #[serde(default)]
    pub(super) label: String,
    #[serde(default)]
    pub(super) count: String,
}

/// What a form of a window is answered, with the list as it is now:
/// `pages/dashboard/integrations/_linked_channels_answer.html`.
#[derive(Default, Serialize)]
pub(super) struct Answer {
    /// Said under the title of the page.
    pub(super) said: Option<String>,
    /// The link of the window, as it is now.
    pub(super) config: Option<Config>,
    pub(super) closes_window: bool,
    /// To this server, made with a new link.
    pub(super) server_invite: Option<String>,
    pub(super) text: Texts,
}

/// The only ones the list tells.
pub(super) const TOLD_RELAYS: [&str; 4] =
    ["relayText", "relayImages", "relayEdits", "relayDeletes"];
