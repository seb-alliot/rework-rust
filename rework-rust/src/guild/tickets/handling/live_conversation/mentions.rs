//! The names behind the mentions.
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    tokio::task::JoinSet,
};

use super::{
    Members, answered,
    shown_message::{filled, list, member_of, role_of},
    text,
};
use base::discord::server_content::server::{self, Server};

static USER_MENTION: LazyLock<Regex> = LazyLock::new(|| pattern(r"<@!?([0-9]{15,25})>"));

static ROLE_MENTION: LazyLock<Regex> = LazyLock::new(|| pattern(r"<@&([0-9]{15,25})>"));

static CHANNEL_MENTION: LazyLock<Regex> = LazyLock::new(|| pattern(r"<#([0-9]{15,25})>"));

static EMOJI: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"<(a?):([A-Za-z0-9_]{2,32}):([0-9]{15,25})>"));

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("the pattern is written here")
}

/// The texts of a message where a mention or an emoji can stand.
pub(super) fn texts_of(message: &Value) -> Vec<&str> {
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
pub(super) struct Mentioned {
    pub(super) users: Map<String, Value>,
    pub(super) roles: Map<String, Value>,
    channels: Map<String, Value>,
    emojis: Map<String, Value>,
}

impl Mentioned {
    pub(super) fn add_role(&mut self, server: Option<&Server>, id: &str) {
        let Some(role) = role_of(server, id) else {
            return;
        };
        let mut shown = json!({ "name": role.name });
        if role.color != 0 {
            shown["color"] = json!(format!("#{:06x}", role.color));
        }
        self.roles.insert(id.to_string(), shown);
    }

    pub(super) fn add_text(&mut self, written: &str, server: Option<&Server>, members: &Members) {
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
    pub(super) fn shown(self) -> Value {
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
pub(super) fn commanders(message: &Value) -> impl Iterator<Item = &Value> {
    ["interaction", "interaction_metadata"]
        .into_iter()
        .filter_map(move |name| filled(message.get(name)?, "user"))
}

/// Everyone the conversation names, as members of the server. Asked together,
/// and kept for a moment (`server::member`); someone Discord doesn't tell about
/// shows as their account.
pub(super) async fn members_of(guild_id: &str, messages: &[Value]) -> Members {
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
