//! What is being said in the channel of a ticket, in the shape of Discord's
//! API that the reader of the dashboard draws, with the names of the mentions
//! and how each author showed (the bot's `transcriptData.ts`).
use runique::prelude::{
    serde_json::{self, Map, Value, json},
    *,
};
use runique::tokio::task::JoinSet;

use crate::{
    common::{format::iso_date, sent_values::date_in},
    discord::{
        api::as_bot,
        channels::{self, Found},
        identities::{account_avatar, avatar_of},
        present_members::usual_picture,
        server::{self, Member, Server, User, kind},
    },
    entities::ticket_web_message as written_elsewhere,
};

const PICTURE: u16 = 128;
/// The latest messages of the channel shown.
const MOST_MESSAGES: usize = 50;
/// Discord marks a verified application in its public flags.
const VERIFIED_BOT: u64 = 1 << 16;

static USER_MENTION: LazyLock<Regex> = LazyLock::new(|| pattern(r"<@!?([0-9]{15,25})>"));
static ROLE_MENTION: LazyLock<Regex> = LazyLock::new(|| pattern(r"<@&([0-9]{15,25})>"));
static CHANNEL_MENTION: LazyLock<Regex> = LazyLock::new(|| pattern(r"<#([0-9]{15,25})>"));
static EMOJI: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"<(a?):([A-Za-z0-9_]{2,32}):([0-9]{15,25})>"));

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("the pattern is written here")
}

type Members = HashMap<String, Arc<Option<Member>>>;

/// A conversation as the page reads it.
#[derive(Default)]
pub(super) struct Conversation {
    pub messages: Vec<Value>,
    pub entities: Value,
    pub authors: Map<String, Value>,
}

impl Conversation {
    /// From one already written, a transcript's.
    pub fn written(conversation: Value) -> Self {
        let Value::Object(mut parts) = conversation else {
            return Self::empty();
        };
        let messages = match parts.remove("messages") {
            Some(Value::Array(messages)) => messages,
            _ => Vec::new(),
        };
        let authors = match parts.remove("authors") {
            Some(Value::Object(authors)) => authors,
            _ => Map::new(),
        };
        let entities = parts.remove("entities").unwrap_or_else(|| json!({}));
        Self {
            messages,
            entities,
            authors,
        }
    }

    pub fn empty() -> Self {
        Self {
            entities: json!({}),
            ..Default::default()
        }
    }

    /// Adds what was written outside Discord (the web form, an e-mail, the
    /// dashboard), each message at its date.
    pub fn add_written_elsewhere(&mut self, messages: &[written_elsewhere::Model]) {
        if messages.is_empty() {
            return;
        }
        for message in messages {
            let name = message.author_name.as_str();
            let known = message.author_id.as_deref().filter(|id| !id.is_empty());
            let author_id = known.map_or_else(|| made_up_id('9', name), String::from);
            self.messages.push(json!({
                "id": message.id,
                "channel_id": "",
                "type": 0,
                "author": {
                    "id": author_id,
                    "username": name,
                    "global_name": name,
                    "discriminator": "0",
                    "avatar": null,
                },
                "content": message.content,
                "timestamp": iso_date(&message.created_at),
                "edited_timestamp": null,
                "tts": false,
                "mention_everyone": false,
                "mentions": [],
                "mention_roles": [],
                "attachments": [],
                "embeds": [],
                "pinned": false,
            }));
            self.authors.entry(author_id).or_insert_with(|| {
                json!({
                    "displayName": name,
                    "avatarUrl": "",
                    "bot": false,
                    "verified": false,
                })
            });
        }
        self.messages
            .sort_by_cached_key(|message| message["timestamp"].as_str().and_then(date_in));
    }
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or_default()
}

fn list<'a>(value: &'a Value, name: &str) -> impl Iterator<Item = &'a Value> {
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
fn filled<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    value.get(name).filter(|field| !field.is_null())
}

/// The fields `always` kept, `null` when they are missing, and those of
/// `when_filled` kept only when they say something.
fn picked(from: &Value, always: &[&str], when_filled: &[&str]) -> Map<String, Value> {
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
fn made_up_id(first: char, text: &str) -> String {
    const MOST: u128 = 100_000_000_000_000_000;
    let digest = text.chars().fold(2_166_136_261_u128, |digest, letter| {
        ((digest ^ u128::from(u32::from(letter))) * 16_777_619) % MOST
    });
    format!("{first}{digest:017}")
}

/// Who wrote a message. A webhook has a single identifier for all the faces it
/// takes, the staff's answers among them: each face gets its own.
fn author_id(message: &Value) -> String {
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
    let mut shown = picked(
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
        let tag = picked(
            tag,
            &["identity_guild_id", "identity_enabled", "tag", "badge"],
            &[],
        );
        shown.insert("primary_guild".to_string(), Value::Object(tag));
    }
    Value::Object(shown)
}

fn shown_attachment(attachment: &Value) -> Value {
    let mut shown = picked(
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

fn shown_reaction(reaction: &Value) -> Value {
    let emoji = &reaction["emoji"];
    let mut face = picked(emoji, &["id", "name"], &[]);
    if is_true(emoji, "animated") {
        face.insert("animated".to_string(), Value::Bool(true));
    }
    let count = |name: &str| {
        let counted = reaction.pointer(&format!("/count_details/{name}"));
        counted.and_then(Value::as_i64).unwrap_or(0)
    };
    json!({
        "emoji": face,
        "count": reaction.get("count").and_then(Value::as_i64).unwrap_or(0),
        "count_details": { "burst": count("burst"), "normal": count("normal") },
        "me": is_true(reaction, "me"),
        "me_burst": is_true(reaction, "me_burst"),
        "burst_colors": filled(reaction, "burst_colors").cloned().unwrap_or(json!([])),
    })
}

/// What a command that made the message answer to was.
fn shown_metadata(metadata: &Value) -> Value {
    let mut shown = picked(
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
fn shown_message(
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
        .map(|sticker| picked(sticker, &["id", "name", "format_type"], &[]))
        .collect();
    if !stickers.is_empty() {
        shown["sticker_items"] = json!(stickers);
    }
    let reactions: Vec<Value> = list(message, "reactions").map(shown_reaction).collect();
    if !reactions.is_empty() {
        shown["reactions"] = json!(reactions);
    }
    if let Some(reference) = filled(message, "message_reference") {
        let mut link = picked(reference, &[], &["message_id", "channel_id", "guild_id"]);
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
        let mut kept = picked(command, &["id", "type", "name"], &[]);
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

fn member_of<'a>(members: &'a Members, user_id: &str) -> Option<&'a Member> {
    (**members.get(user_id)?).as_ref()
}

fn role_of<'a>(server: Option<&'a Server>, id: &str) -> Option<&'a server::Role> {
    server?.roles.iter().find(|role| role.id == id)
}

/// The name an account shows outside any server.
fn account_name(user: &Value) -> &str {
    let chosen = text(user, "global_name");
    if chosen.is_empty() {
        text(user, "username")
    } else {
        chosen
    }
}

/// How an author showed: their name and picture on the server, the colour of
/// their highest role that has one.
fn shown_author(user: &Value, member: Option<&Member>, server: Option<&Server>) -> Value {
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

/// The texts of a message where a mention or an emoji can stand.
fn texts_of(message: &Value) -> Vec<&str> {
    fn walk<'a>(node: &'a Value, texts: &mut Vec<&'a str>) {
        match node {
            Value::Object(fields) => {
                texts.extend(fields.get("content").and_then(Value::as_str));
                fields.values().for_each(|field| walk(field, texts));
            }
            Value::Array(nodes) => nodes.iter().for_each(|node| walk(node, texts)),
            _ => {}
        }
    }
    let mut texts = vec![text(message, "content")];
    for embed in list(message, "embeds") {
        texts.extend([text(embed, "title"), text(embed, "description")]);
        texts.push(text(&embed["footer"], "text"));
        texts.push(text(&embed["author"], "name"));
        for field in list(embed, "fields") {
            texts.extend([text(field, "name"), text(field, "value")]);
        }
    }
    list(message, "components").for_each(|component| walk(component, &mut texts));
    texts
}

/// The names of what the messages mention.
#[derive(Default)]
struct Mentioned {
    users: Map<String, Value>,
    roles: Map<String, Value>,
    channels: Map<String, Value>,
    emojis: Map<String, Value>,
}

impl Mentioned {
    fn add_role(&mut self, server: Option<&Server>, id: &str) {
        let Some(role) = role_of(server, id) else {
            return;
        };
        let mut shown = json!({ "name": role.name });
        if role.color != 0 {
            shown["color"] = json!(format!("#{:06x}", role.color));
        }
        self.roles.insert(id.to_string(), shown);
    }

    fn add_text(&mut self, written: &str, server: Option<&Server>, members: &Members) {
        for found in USER_MENTION.captures_iter(written) {
            if let Some(member) = member_of(members, &found[1]) {
                let shown = json!({ "name": member.shown_name() });
                self.users.insert(found[1].to_string(), shown);
            }
        }
        for found in ROLE_MENTION.captures_iter(written) {
            self.add_role(server, &found[1]);
        }
        for found in CHANNEL_MENTION.captures_iter(written) {
            if let Some(channel) = server.and_then(|server| server.channel(&found[1])) {
                let shown = json!({ "name": channel.name });
                self.channels.insert(found[1].to_string(), shown);
            }
        }
        for found in EMOJI.captures_iter(written) {
            let (id, kind) = (&found[3], if found[1].is_empty() { "png" } else { "gif" });
            let image = format!("https://cdn.discordapp.com/emojis/{id}.{kind}?size=48");
            let shown = json!({ "name": &found[2], "image": image });
            self.emojis.insert(id.to_string(), shown);
        }
    }

    /// Only the kinds something was found of.
    fn shown(self) -> Value {
        let kinds = [
            ("users", self.users),
            ("roles", self.roles),
            ("channels", self.channels),
            ("emojis", self.emojis),
        ];
        let kinds = kinds.into_iter().filter(|(_, found)| !found.is_empty());
        Value::Object(
            kinds
                .map(|(name, found)| (name.to_string(), Value::Object(found)))
                .collect(),
        )
    }
}

/// The accounts a message shows as authors, besides its own.
fn commanders(message: &Value) -> impl Iterator<Item = &Value> {
    ["interaction", "interaction_metadata"]
        .into_iter()
        .filter_map(move |name| filled(message.get(name)?, "user"))
}

/// The message another one answers, in the same channel; `None` when it was
/// deleted.
fn answered(message: &Value) -> Option<&Value> {
    let reference = filled(message, "message_reference")?;
    let is_same_channel = reference.get("channel_id") == message.get("channel_id");
    filled(message, "referenced_message").filter(|_| is_same_channel)
}

/// Everyone the conversation names, as members of the server. Asked together,
/// and kept for a moment (`server::member`); someone Discord doesn't tell about
/// shows as their account.
async fn members_of(guild_id: &str, messages: &[Value]) -> Members {
    let mut ids: HashSet<String> = HashSet::new();
    for message in messages {
        let said = [Some(message), answered(message)];
        for message in said.into_iter().flatten() {
            if filled(message, "webhook_id").is_none() {
                ids.insert(text(&message["author"], "id").to_string());
            }
            for written in texts_of(message) {
                let named = USER_MENTION.captures_iter(written);
                ids.extend(named.map(|found| found[1].to_string()));
            }
        }
        let others = list(message, "mentions").chain(commanders(message));
        ids.extend(others.map(|user| text(user, "id").to_string()));
    }
    ids.remove("");

    let mut answers = JoinSet::new();
    for id in ids {
        let guild_id = guild_id.to_string();
        answers.spawn(async move {
            let member = server::member(&guild_id, &id).await.ok()?;
            Some((id, member))
        });
    }
    let mut members = Members::new();
    while let Some(answer) = answers.join_next().await {
        members.extend(answer.ok().flatten());
    }
    members
}

/// Whether a ticket can live in the channel: a text one, or a thread.
fn holds_a_ticket(channel: &Found) -> bool {
    channel.is_text()
        || matches!(
            channel.kind,
            kind::ANNOUNCEMENT_THREAD | kind::PUBLIC_THREAD | kind::PRIVATE_THREAD
        )
}

/// The name of the channel and its latest messages, the oldest first. Without
/// a channel Discord still shows, there is no name and nothing was said.
pub(super) async fn read(channel_id: Option<&str>) -> (Option<String>, Conversation) {
    let Some(channel_id) = channel_id else {
        return (None, Conversation::empty());
    };
    let path = format!("/channels/{channel_id}/messages?limit={MOST_MESSAGES}");
    let (channel, messages) = tokio::join!(channels::read(channel_id), as_bot::<Vec<Value>>(&path));
    let channel = channel.ok().flatten().filter(holds_a_ticket);
    let Some((name, guild_id)) = channel.and_then(|found| Some((found.name, found.guild_id?)))
    else {
        return (None, Conversation::empty());
    };
    let mut messages = messages.unwrap_or_default();
    if messages.is_empty() {
        return (Some(name), Conversation::empty());
    }
    messages.reverse();

    // The server of the channel: the staff's own, for some tickets.
    let (known, members) =
        tokio::join!(server::server(&guild_id), members_of(&guild_id, &messages));
    let known = known.ok();
    let server = known.as_deref().and_then(Option::as_ref);
    (Some(name), as_shown(&messages, server, &members))
}

fn as_shown(messages: &[Value], server: Option<&Server>, members: &Members) -> Conversation {
    let mut mentioned = Mentioned::default();
    let mut authors: Map<String, Value> = Map::new();
    let mut shown: Vec<Value> = Vec::with_capacity(messages.len());
    for message in messages {
        let answered = answered(message);
        shown.push(shown_message(message, answered, server, members));

        for message in [Some(message), answered].into_iter().flatten() {
            let user = &message["author"];
            let is_webhook = filled(message, "webhook_id").is_some();
            let member = member_of(members, text(user, "id")).filter(|_| !is_webhook);
            authors
                .entry(author_id(message))
                .or_insert_with(|| shown_author(user, member, server));
        }
        for user in commanders(message) {
            let member = member_of(members, text(user, "id"));
            authors
                .entry(text(user, "id"))
                .or_insert_with(|| shown_author(user, member, server));
        }

        let mut texts = texts_of(message);
        texts.extend(answered.map(|answered| text(answered, "content")));
        mentioned.add_text(&texts.join("\n"), server, members);
        // Discord names those it found itself, even gone from the server.
        for user in list(message, "mentions") {
            let id = text(user, "id");
            let name =
                member_of(members, id).map_or_else(|| account_name(user), Member::shown_name);
            mentioned
                .users
                .entry(id)
                .or_insert_with(|| json!({ "name": name }));
        }
        for role in list(message, "mention_roles").filter_map(Value::as_str) {
            mentioned.add_role(server, role);
        }
    }
    Conversation {
        messages: shown,
        entities: mentioned.shown(),
        authors,
    }
}
