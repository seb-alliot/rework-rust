//! The messages the bot posts again to keep them the last of a channel.
use runique::prelude::serde_json;
use runique::prelude::*;

use dashboard_frame::visit::{member_visit::Visit, server_choices};
use forms_channels_management::{PINNED_LIMITS, PinnedLimits};
use guild_channels::management::sticky_messages;
use guild_core::access::Own;
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::{Choice, with_missing_choices},
    writing::translated_texts::{text, text_with},
};

/// `/channels-management/sticky`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    stickies: Vec<Pinned>,
}

/// Read as the bot writes them; the template takes them by their Rust names.
#[derive(Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
struct Pinned {
    /// `None` until it is saved.
    id: Option<String>,
    channel_id: Option<String>,
    enabled: bool,
    content: Option<String>,
    embed_enabled: bool,
    embed_title: Option<String>,
    embed_color: Option<String>,
    message_threshold: i64,
    cooldown_seconds: i64,
    idle_repost_minutes: i64,
    /// An instant: the browser writes it on its own clock.
    expires_at: Option<String>,
    json_enabled: bool,
    json_payload: Option<String>,
    webhook_enabled: bool,
    webhook_name: Option<String>,
    webhook_avatar_url: Option<String>,
}

impl Default for Pinned {
    fn default() -> Self {
        Self {
            id: None,
            channel_id: None,
            enabled: true,
            content: None,
            embed_enabled: false,
            embed_title: None,
            embed_color: None,
            message_threshold: 5,
            cooldown_seconds: 10,
            idle_repost_minutes: 0,
            expires_at: None,
            json_enabled: false,
            json_payload: None,
            webhook_enabled: false,
            webhook_name: None,
            webhook_avatar_url: None,
        }
    }
}

#[derive(Serialize)]
pub struct PinnedMessages {
    messages: Vec<Pinned>,
    /// What one the member adds starts with.
    new: Pinned,
    channels: Vec<Choice>,
    limits: PinnedLimits,
    example: String,
    marks: String,
    json_hint: String,
}

/// A message as Discord takes it, written in the field to start from.
#[derive(Serialize)]
struct Example {
    content: &'static str,
    embeds: [ExampleEmbed; 1],
}

#[derive(Serialize)]
struct ExampleEmbed {
    color: u32,
    description: String,
    title: String,
}

pub async fn load(visit: &Visit) -> Option<PinnedMessages> {
    let (answer, channels) = tokio::join!(
        read_answer::<Answer>(sticky_messages::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
        server_choices::text_channels(visit),
    );
    let messages = answer?.stickies;
    let saved: Vec<_> = messages.iter().map(|message| &message.channel_id).collect();
    // The marks themselves: they are the words the bot replaces.
    let marks = text_with(
        "cm_sticky_placeholders_hint",
        &[
            ("server", "{server}"),
            ("membres", "{membres}"),
            ("salons", "{salons}"),
            ("members", "{members}"),
            ("channelCount", "{channelCount}"),
            ("boosts", "{boosts}"),
        ],
    );
    let example = Example {
        content: "",
        embeds: [ExampleEmbed {
            color: 5_793_266,
            description: text("cmx_sticky_example_desc"),
            title: text("cmx_sticky_example_title"),
        }],
    };
    Some(PinnedMessages {
        channels: with_missing_choices(channels.unwrap_or_default(), &saved, ""),
        new: Pinned::default(),
        limits: PINNED_LIMITS,
        example: serde_json::to_string_pretty(&example).unwrap_or_default(),
        json_hint: format!("{} {marks}", text("cm_sticky_json_hint")),
        marks,
        messages,
    })
}
