//! The messages the bot posts again to keep them the last of a channel.
use runique::prelude::serde_json::{self, json};
use runique::prelude::*;

use crate::guild::access::Own;
use crate::guild::channels::sticky_messages;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    form_choices::{self, Choice, keeping},
    member_visit::Visit,
    translated_texts::{text, text_with},
};

/// The limits of the bot (`stickyMessageService.ts`).
#[derive(Serialize)]
struct Limits {
    content: u32,
    json: u32,
    messages: u32,
    cooldown: u32,
    idle: u32,
}

const LIMITS: Limits = Limits {
    content: 2000,
    json: 65_536,
    messages: 200,
    cooldown: 3600,
    idle: 10_080,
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
    limits: Limits,
    example: String,
    marks: String,
    json_hint: String,
    /// What to say when Discord refuses what was saved.
    rejected: String,
}

pub async fn load(visit: &Visit) -> Option<PinnedMessages> {
    let (answer, channels) = tokio::join!(
        read_answer::<Answer>(sticky_messages::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
        form_choices::text_channels(visit),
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
    let example = json!({
        "content": "",
        "embeds": [{
            "title": text("cmx_sticky_example_title"),
            "description": text("cmx_sticky_example_desc"),
            "color": 5_793_266,
        }],
    });
    Some(PinnedMessages {
        channels: keeping(channels.unwrap_or_default(), &saved, ""),
        new: Pinned::default(),
        limits: LIMITS,
        example: serde_json::to_string_pretty(&example).unwrap_or_default(),
        json_hint: format!("{} {marks}", text("cm_sticky_json_hint")),
        marks,
        rejected: text_with(
            "api_err_tv_sticky_json_invalid",
            &[("detail", "{rejection}")],
        ),
        messages,
    })
}
