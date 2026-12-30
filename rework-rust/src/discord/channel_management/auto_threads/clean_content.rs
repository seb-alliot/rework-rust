//! The text of a message as Discord shows it: the members, the roles, the channels, the
//! emojis and the commands under their names (`cleanContent` of discord.js).
use runique::{prelude::*, regex::Captures};
use twilight_model::gateway::payload::incoming::MessageCreate;

use base_discord::server_content::server::{self, Server};

/// How many members Discord is asked for, for a single message.
const MOST_ASKED: usize = 10;

static MENTION: LazyLock<Regex> = LazyLock::new(|| {
    let mention = concat!(
        r"<(?:(?P<kind>@[!&]?|#)",
        r"|(?:/(?P<command>[-_\p{L}\p{N}\p{sc=Deva}\p{sc=Thai} ]+):)",
        r"|(?:a?:(?P<emoji>[0-9A-Za-z_]+):))",
        r"(?P<id>[0-9]{17,19})>",
    );
    Regex::new(mention).expect("the pattern of a mention is a valid one")
});

/// What nobody knows stays as it was written.
pub async fn of(message: &MessageCreate, server: &Server) -> String {
    let text = message.content.as_str();
    if !text.contains('<') {
        return text.to_string();
    }
    let names = member_names(message, server.id()).await;
    let shown = |found: &Captures<'_>| {
        let id = &found["id"];
        if let Some(command) = found.name("command") {
            return format!("/{}", command.as_str());
        }
        if let Some(emoji) = found.name("emoji") {
            return format!(":{}:", emoji.as_str());
        }
        let (sign, name) = match &found["kind"] {
            "#" => ('#', server.channel(id).map(|channel| channel.name.as_str())),
            "@&" => {
                let role = server.roles.iter().find(|role| role.id == id);
                ('@', role.map(|role| role.name.as_str()))
            }
            _ => ('@', names.get(id).map(String::as_str)),
        };
        name.map_or_else(|| found[0].to_string(), |name| format!("{sign}{name}"))
    };
    MENTION.replace_all(text, shown).into_owned()
}

/// The names of the members the text mentions, by identifier.
async fn member_names(message: &MessageCreate, guild_id: &str) -> HashMap<String, String> {
    let ids: HashSet<String> = MENTION
        .captures_iter(&message.content)
        .filter(|found| {
            let kind = found.name("kind").map(|kind| kind.as_str());
            matches!(kind, Some("@" | "@!"))
        })
        .map(|found| found["id"].to_string())
        .collect();
    let mut names = HashMap::new();
    let mut asked = 0;
    for id in ids {
        let mention = message
            .mentions
            .iter()
            .find(|mention| mention.id.to_string() == id);
        let member = mention.and_then(|mention| mention.member.as_ref());
        let nick = member.and_then(|member| member.nick.clone());
        let mut name = nick.filter(|nick| !nick.is_empty());
        if name.is_none() && asked < MOST_ASKED {
            asked += 1;
            name = shown_name(guild_id, &id, mention.is_some()).await;
        }
        let name = name.or_else(|| mention.map(|mention| mention.name.clone()));
        if let Some(name) = name {
            names.insert(id, name);
        }
    }
    names
}

/// The name of the member, else of the account when the message does mention it. Discord
/// silent, the message isn't held for a name.
async fn shown_name(guild_id: &str, id: &str, is_mentioned: bool) -> Option<String> {
    let member = server::member(guild_id, id).await.ok()?;
    if let Some(member) = &*member {
        return Some(member.shown_name().to_string());
    }
    if !is_mentioned {
        return None;
    }
    let account = server::ask_user(id).await.ok()??;
    let global_name = account.global_name.filter(|name| !name.is_empty());
    Some(global_name.unwrap_or(account.username))
}
