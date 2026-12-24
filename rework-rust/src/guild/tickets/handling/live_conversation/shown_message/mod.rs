//! A message in the shape of Discord's API.
mod answers;

pub use answers::{ShownReaction, ShownReactionCountDetails};
use runique::prelude::serde_json::{self, Map, Value, json};

use super::{Members, PICTURE, text};
use base::{
    common::{web::sent_values::date_in, writing::format::iso_date},
    discord::{
        people::{
            identities::{account_avatar, avatar_of},
            present_members::usual_picture,
        },
        server_content::server::{self, Member, Server, User},
    },
};

/// Discord marks a verified application in its public flags.
const VERIFIED_BOT: u64 = 1 << 16;

pub(super) fn list<'a>(value: &'a Value, name: &str) -> impl Iterator<Item = &'a Value> {
    value
        .get(name)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn is_true(value: &Value, name: &str) -> bool {
    value.get(name).and_then(Value::as_bool) == Some(true)
}

/// A field that is there and isn't `null`.
pub(super) fn filled<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    value.get(name).filter(|field| !field.is_null())
}

/// The fields `always` kept, `null` when they are missing, and those of
/// `when_filled` kept only when they say something.
fn picked_fields(from: &Value, always: &[&str], when_filled: &[&str]) -> Map<String, Value> {
    let kept = always
        .iter()
        .map(|name| (*name, from.get(*name).unwrap_or(&Value::Null)));
    let others = when_filled
        .iter()
        .filter_map(|name| Some((*name, filled(from, name)?)));
    kept.chain(others)
        .map(|(name, field)| (name.to_string(), field.clone()))
        .collect()
}

/// An identifier of digits made from a text, always the same for the same
/// one: the reader draws the usual avatar from it.
pub(super) fn made_up_id(first: char, text: &str) -> String {
    const MOST: u128 = 100_000_000_000_000_000;
    let digest = text.chars().fold(2_166_136_261_u128, |digest, letter| {
        ((digest ^ u128::from(u32::from(letter))) * 16_777_619) % MOST
    });
    format!("{first}{digest:017}")
}

/// Who wrote a message. A webhook has a single identifier for all the faces it
/// takes, the staff's answers among them: each face gets its own.
pub(super) fn author_id(message: &Value) -> String {
    let author = &message["author"];
    match filled(message, "webhook_id").and_then(Value::as_str) {
        Some(webhook) => {
            let (name, picture) = (text(author, "username"), text(author, "avatar"));
            made_up_id('8', &format!("{webhook}:{name}:{picture}"))
        }
        None => text(author, "id").to_string(),
    }
}

fn shown_user(user: &Value) -> Value {
    let mut shown = picked_fields(
        user,
        &["id", "username", "global_name", "discriminator", "avatar"],
        &[],
    );
    for name in ["bot", "system"] {
        if is_true(user, name) {
            shown.insert(name.to_string(), Value::Bool(true));
        }
    }
    let flags = filled(user, "public_flags").cloned();
    shown.insert("public_flags".to_string(), flags.unwrap_or(json!(0)));
    if let Some(tag) = filled(user, "primary_guild") {
        let tag = picked_fields(
            tag,
            &["identity_guild_id", "identity_enabled", "tag", "badge"],
            &[],
        );
        shown.insert("primary_guild".to_string(), Value::Object(tag));
    }
    Value::Object(shown)
}

fn shown_attachment(attachment: &Value) -> Value {
    let mut shown = picked_fields(
        attachment,
        &["id", "filename", "url", "proxy_url", "size"],
        &[
            "content_type",
            "description",
            "width",
            "height",
            "duration_secs",
            "waveform",
            "flags",
        ],
    );
    if shown.get("flags").and_then(Value::as_u64) == Some(0) {
        shown.remove("flags");
    }
    Value::Object(shown)
}

fn shown_reaction(reaction: &Value) -> ShownReaction {
    let emoji = &reaction["emoji"];
    let mut face = picked_fields(emoji, &["id", "name"], &[]);
    if is_true(emoji, "animated") {
        face.insert("animated".to_string(), Value::Bool(true));
    }
    let count = |name: &str| {
        let counted = reaction.pointer(&format!("/count_details/{name}"));
        counted.and_then(Value::as_i64).unwrap_or(0)
    };
    ShownReaction {
        emoji: face,
        count: reaction.get("count").and_then(Value::as_i64).unwrap_or(0),
        count_details: ShownReactionCountDetails {
            burst: count("burst"),
            normal: count("normal"),
        },
        me: is_true(reaction, "me"),
        me_burst: is_true(reaction, "me_burst"),
        burst_colors: filled(reaction, "burst_colors")
            .cloned()
            .unwrap_or(json!([])),
    }
}

/// What a command that made the message answer to was.
fn shown_metadata(metadata: &Value) -> Value {
    let mut shown = picked_fields(
        metadata,
        &["id", "type", "authorizing_integration_owners"],
        &["original_response_message_id", "interacted_message_id"],
    );
    shown.insert("user".to_string(), shown_user(&metadata["user"]));
    if let Some(former) = filled(metadata, "triggering_interaction_metadata") {
        let former = shown_metadata(former);
        shown.insert("triggering_interaction_metadata".to_string(), former);
    }
    Value::Object(shown)
}

/// A message, with the one it answers when it is known.
pub(super) fn shown_message(
    message: &Value,
    answered: Option<&Value>,
    server: Option<&Server>,
    members: &Members,
) -> Value {
    let date = |name: &str| {
        let date = date_in(text(message, name));
        date.as_ref().map(iso_date)
    };
    let mut author = shown_user(&message["author"]);
    author["id"] = Value::String(author_id(message));
    let mentions: Vec<Value> = list(message, "mentions").map(shown_user).collect();
    let roles: Vec<&str> = list(message, "mention_roles")
        .filter_map(Value::as_str)
        .filter(|id| role_of(server, id).is_some())
        .collect();
    let attachments: Vec<Value> = list(message, "attachments").map(shown_attachment).collect();

    let mut shown = json!({
        "id": message["id"],
        "channel_id": message["channel_id"],
        "type": message["type"],
        "author": author,
        "content": text(message, "content"),
        "timestamp": date("timestamp"),
        "edited_timestamp": date("edited_timestamp"),
        "tts": is_true(message, "tts"),
        "mention_everyone": is_true(message, "mention_everyone"),
        "mentions": mentions,
        "mention_roles": roles,
        "attachments": attachments,
        "embeds": list(message, "embeds").collect::<Vec<_>>(),
        "components": list(message, "components").collect::<Vec<_>>(),
        "pinned": is_true(message, "pinned"),
        "flags": message.get("flags").and_then(Value::as_u64).unwrap_or(0),
    });
    if let Some(webhook) = filled(message, "webhook_id") {
        shown["webhook_id"] = webhook.clone();
    }
    let stickers: Vec<_> = list(message, "sticker_items")
        .map(|sticker| picked_fields(sticker, &["id", "name", "format_type"], &[]))
        .collect();
    if !stickers.is_empty() {
        shown["sticker_items"] = json!(stickers);
    }
    let reactions: Vec<_> = list(message, "reactions").map(shown_reaction).collect();
    if !reactions.is_empty() {
        shown["reactions"] = json!(reactions);
    }
    if let Some(reference) = filled(message, "message_reference") {
        let mut link = picked_fields(reference, &[], &["message_id", "channel_id", "guild_id"]);
        let kind = filled(reference, "type").cloned().unwrap_or(json!(0));
        link.insert("type".to_string(), kind);
        shown["message_reference"] = Value::Object(link);
    }
    if let Some(answered) = answered {
        // As in Discord's API, a message answered doesn't tell the one it
        // answers itself.
        shown["referenced_message"] = shown_message(answered, None, server, members);
    }
    if let Some(command) = filled(message, "interaction") {
        let mut kept = picked_fields(command, &["id", "type", "name"], &[]);
        kept.insert("user".to_string(), shown_user(&command["user"]));
        shown["interaction"] = Value::Object(kept);
    }
    if let Some(metadata) = filled(message, "interaction_metadata") {
        shown["interaction_metadata"] = shown_metadata(metadata);
    }
    if filled(message, "webhook_id").is_none()
        && let Some(member) = member_of(members, text(&message["author"], "id"))
    {
        shown["member"] = json!({ "nick": member.nick, "avatar": member.avatar });
    }
    shown
}

pub(super) fn member_of<'a>(members: &'a Members, user_id: &str) -> Option<&'a Member> {
    (**members.get(user_id)?).as_ref()
}

pub(super) fn role_of<'a>(server: Option<&'a Server>, id: &str) -> Option<&'a server::Role> {
    server?.roles.iter().find(|role| role.id == id)
}

/// The name an account shows outside any server.
pub(super) fn account_name(user: &Value) -> &str {
    let chosen = text(user, "global_name");
    if chosen.is_empty() {
        text(user, "username")
    } else {
        chosen
    }
}

/// How an author showed: their name and picture on the server, the colour of
/// their highest role that has one.
pub(super) fn shown_author(
    user: &Value,
    member: Option<&Member>,
    server: Option<&Server>,
) -> Value {
    let user_id = text(user, "id");
    let picture = match (member, server) {
        (Some(member), Some(server)) => avatar_of(server.id(), member, PICTURE),
        _ => serde_json::from_value::<User>(user.clone())
            .ok()
            .and_then(|user| account_avatar(&user, PICTURE)),
    };
    // An old account, or a webhook, has its usual picture from its number.
    let usual = || match text(user, "discriminator") {
        "" | "0" => usual_picture(user_id),
        number => {
            let place = number.parse::<u32>().unwrap_or(0) % 5;
            format!("https://cdn.discordapp.com/embed/avatars/{place}.png")
        }
    };
    let mut shown = json!({
        "displayName": member.map_or_else(|| account_name(user), Member::shown_name),
        "avatarUrl": picture.unwrap_or_else(usual),
        "bot": is_true(user, "bot"),
        "verified": user
            .get("public_flags")
            .and_then(Value::as_u64)
            .is_some_and(|flags| flags & VERIFIED_BOT != 0),
    });
    if let (Some(member), Some(server)) = (member, server) {
        let coloured = server.roles_of(member).filter(|role| role.color != 0);
        if let Some(role) = coloured.max_by_key(|role| role.position) {
            shown["color"] = json!(format!("#{:06x}", role.color));
        }
    }
    shown
}
