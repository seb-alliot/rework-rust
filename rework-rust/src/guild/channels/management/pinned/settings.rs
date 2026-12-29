//! What the staff writes of a pinned message, checked as `saveSticky` does in the bot.
use runique::{
    prelude::{
        serde_json::{self, Value},
        *,
    },
    translation::t,
};

use base_database::db::now;
use base_discord::server_content::server::{Server, kind};
use base_web::response::Failure;
use base_writing::{
    format::is_hex_color,
    sent_values::{cut_text, date, is_truthy, length, number, text},
};
use entities_channels::sticky_message::{ActiveModel, Model};

const LONGEST_CONTENT: usize = 2000;
const LONGEST_JSON: usize = 65_536;
const LONGEST_TITLE: usize = 256;
const LONGEST_NAME: usize = 80;
const LONGEST_ADDRESS: usize = 512;
const MOST_EMBEDS: usize = 10;
const MOST_COMPONENTS: usize = 40;
const USUAL_COLOR: &str = "#5865F2";
/// The only flag a message written in JSON may carry: made of components alone.
const OF_COMPONENTS: u64 = 1 << 15;

pub(super) fn refused(code: &str) -> Failure {
    Failure::named(StatusCode::BAD_REQUEST, code, &[])
}

/// What Discord or the check of the JSON says against it.
pub(super) fn wrong_json(detail: &str) -> Failure {
    let params = [("detail", detail)];
    Failure::named(StatusCode::BAD_REQUEST, "tv_sticky_json_invalid", &params)
}

/// The name of the channel a pinned message can live in.
pub(super) fn channel_name<'a>(server: &'a Server, channel_id: &str) -> Option<&'a str> {
    let channel = server.channel(channel_id)?;
    matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT).then_some(channel.name.as_str())
}

/// The whole of what is kept: what isn't sent goes back to its usual value.
pub(super) fn checked(sent: &Value) -> Result<ActiveModel, Failure> {
    let content = cut_text(
        sent["content"].as_str().unwrap_or_default(),
        LONGEST_CONTENT,
    );
    let is_json = is_truthy(&sent["jsonEnabled"]);
    let json = cut_text(
        sent["jsonPayload"].as_str().unwrap_or_default(),
        LONGEST_JSON,
    );
    if is_json {
        if let Err(why) = message_in(json) {
            return Err(wrong_json(&t(&format!("api.{why}"))));
        }
    } else if content.trim().is_empty() {
        return Err(refused("tv_sticky_empty"));
    }

    // Discord refuses these words in the name of a webhook.
    let name = cut_text(text(sent.get("webhookName")), LONGEST_NAME);
    let lowered = name.to_lowercase();
    if lowered.contains("discord") || lowered.contains("clyde") {
        return Err(refused("tv_sticky_webhook_name"));
    }
    let avatar = text(sent.get("webhookAvatarUrl"));
    if !avatar.is_empty() && !is_picture_address(avatar) {
        return Err(refused("tv_sticky_avatar_invalid"));
    }

    let enabled = match &sent["enabled"] {
        Value::Null => true,
        sent => is_truthy(sent),
    };
    let expires_at = match &sent["expiresAt"] {
        sent if !is_truthy(sent) => None,
        sent => match date(sent) {
            Some(at) if !enabled || at > now() => Some(at),
            _ => return Err(refused("tv_sticky_expiry_invalid")),
        },
    };
    let color = sent["embedColor"].as_str();
    let color = color.filter(|color| is_hex_color(color));
    let threshold = whole(&sent["messageThreshold"], 5);
    Ok(ActiveModel {
        enabled: Set(enabled),
        content: Set(content.to_string()),
        embed_enabled: Set(is_truthy(&sent["embedEnabled"])),
        embed_title: Set(some(cut_text(
            sent["embedTitle"].as_str().unwrap_or_default(),
            LONGEST_TITLE,
        ))),
        embed_color: Set(color.unwrap_or(USUAL_COLOR).to_string()),
        message_threshold: Set(if threshold == 0 {
            5
        } else {
            threshold.clamp(1, 200)
        }),
        cooldown_seconds: Set(whole(&sent["cooldownSeconds"], 10).clamp(0, 3600)),
        idle_repost_minutes: Set(whole(&sent["idleRepostMinutes"], 0).clamp(0, 10_080)),
        expires_at: Set(expires_at),
        json_enabled: Set(is_json),
        json_payload: Set(some(json)),
        webhook_enabled: Set(is_truthy(&sent["webhookEnabled"])),
        webhook_name: Set(some(name)),
        webhook_avatar_url: Set(some(avatar)),
        ..Default::default()
    })
}

/// Whether what Discord shows changed since `before`: it is then posted again.
pub(super) fn shows_otherwise(before: &Model, now: &Model) -> bool {
    !before.enabled
        || before.content != now.content
        || before.embed_enabled != now.embed_enabled
        || before.embed_title != now.embed_title
        || before.embed_color != now.embed_color
        || before.json_enabled != now.json_enabled
        || before.json_payload != now.json_payload
        || before.webhook_enabled != now.webhook_enabled
        || before.webhook_name != now.webhook_name
        || before.webhook_avatar_url != now.webhook_avatar_url
}

fn some(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_string())
}

/// `usual` when nothing is sent, 0 for what isn't a number.
fn whole(sent: &Value, usual: i32) -> i32 {
    if sent.is_null() {
        return usual;
    }
    number(Some(sent)).map_or(0, |number| number.floor() as i32)
}

fn is_picture_address(address: &str) -> bool {
    let start = address.get(..8);
    start.is_some_and(|start| start.eq_ignore_ascii_case("https://"))
        && address.len() > 8
        && length(address) <= LONGEST_ADDRESS
        && !address.contains(char::is_whitespace)
}

/// The parts of the message written in `json` that Discord is sent; the name of the
/// text that says what is wrong otherwise.
pub(super) fn message_in(json: &str) -> Result<serde_json::Map<String, Value>, &'static str> {
    let read: Value = serde_json::from_str(json).map_err(|_| "sticky_json_unreadable")?;
    let Value::Object(mut read) = read else {
        return Err("sticky_json_not_object");
    };
    let mut kept = serde_json::Map::new();
    let mut says_something = false;
    if let Some(content) = read.remove("content") {
        let text = content.as_str().ok_or("sticky_json_content_not_text")?;
        if length(text) > LONGEST_CONTENT {
            return Err("sticky_json_content_too_long");
        }
        says_something |= !text.is_empty();
        kept.insert("content".to_string(), content);
    }
    if let Some(embeds) = read.remove("embeds") {
        let list = embeds.as_array();
        let list = list.filter(|list| list.iter().all(|one| one.is_object() || one.is_array()));
        let list = list.ok_or("sticky_json_embeds_not_list")?;
        if list.len() > MOST_EMBEDS {
            return Err("sticky_json_too_many_embeds");
        }
        says_something |= !list.is_empty();
        kept.insert("embeds".to_string(), embeds);
    }
    if let Some(components) = read.remove("components") {
        let list = components.as_array();
        let list = list.ok_or("sticky_json_components_not_list")?;
        if list.len() > MOST_COMPONENTS {
            return Err("sticky_json_too_many_components");
        }
        says_something |= !list.is_empty();
        kept.insert("components".to_string(), components);
    }
    if let Some(flags) = read.remove("flags") {
        if flags.as_f64() != Some(OF_COMPONENTS as f64) {
            return Err("sticky_json_flag_refused");
        }
        kept.insert("flags".to_string(), OF_COMPONENTS.into());
    }
    if says_something {
        Ok(kept)
    } else {
        Err("sticky_json_empty")
    }
}
