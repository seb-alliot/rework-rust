//! What Discord tells of a channel, for `recognition`.
use std::collections::HashSet;

use runique::prelude::{serde_json::Value, tokio};

use super::recognition::{Facts, Recognised, Said, recognise};
use crate::cycle::NotDone;
use base_discord::{
    DiscordError,
    requests::api::as_bot,
    rights::permissions::VIEW_CHANNEL,
    server_content::server::{self, Channel, Server},
};
use base_writing::sent_values::date_in;

/// The channel around this one: the category of a channel, the channel of a thread.
/// One of a thread put away is read from the server too.
pub(super) fn parent_of<'a>(server: &'a Server, channel: &Channel) -> Option<&'a Channel> {
    server.channel(channel.parent_id()?)
}

fn texts_of_components(parts: &Value, texts: &mut Vec<String>) {
    for part in parts.as_array().into_iter().flatten() {
        texts.extend(part["content"].as_str().map(str::to_string));
        texts_of_components(&part["components"], texts);
    }
}

fn read_message(message: &Value) -> Option<Said> {
    let author = &message["author"];
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let mut texts = vec![text(&message["content"])];
    for embed in message["embeds"].as_array().into_iter().flatten() {
        texts.push(text(&embed["author"]["name"]));
        texts.push(text(&embed["title"]));
        texts.push(text(&embed["description"]));
        let fields = embed["fields"].as_array().into_iter().flatten();
        texts.extend(fields.map(|field| {
            let (name, value) = (text(&field["name"]), text(&field["value"]));
            format!("{name} {value}")
        }));
        texts.push(text(&embed["footer"]["text"]));
    }
    texts_of_components(&message["components"], &mut texts);
    texts.retain(|text| !text.is_empty());
    let mentions = message["mentions"].as_array().into_iter().flatten();
    let members = mentions.filter(|user| !is_bot(user));
    Some(Said {
        author_id: author["id"].as_str()?.to_string(),
        is_bot: is_bot(author) || message["webhook_id"].is_string(),
        at: date_in(message["timestamp"].as_str()?)?,
        text: texts.join("\n"),
        mentions: members
            .filter_map(|user| Some(user["id"].as_str()?.to_string()))
            .collect(),
    })
}

fn is_bot(user: &Value) -> bool {
    user["bot"].as_bool().unwrap_or(false)
}

/// The bots among who wrote, and among who they mention.
fn bots_in(messages: &[Value]) -> impl Iterator<Item = String> {
    messages.iter().flat_map(|message| {
        let mentioned = message["mentions"].as_array().into_iter().flatten();
        let bots = mentioned
            .chain([&message["author"]])
            .filter(|user| is_bot(user));
        bots.filter_map(|user| Some(user["id"].as_str()?.to_string()))
    })
}

/// The members the rules of the channel let in, without the bots.
async fn members_let_in(
    server: &Server,
    channel: &Channel,
    excluded: &HashSet<String>,
) -> Result<Vec<String>, DiscordError> {
    let mut members = Vec::new();
    for id in channel.given_to(VIEW_CHANNEL) {
        if excluded.contains(id) {
            continue;
        }
        let member = server::member(server.id(), id).await?;
        if !(*member).as_ref().is_some_and(|member| member.user.bot) {
            members.push(id.to_string());
        }
    }
    Ok(members)
}

/// The ticket the channel holds, `None` when it isn't one.
pub(super) async fn inspect(
    server: &Server,
    channel: &Channel,
    is_chosen: bool,
) -> Result<Option<Recognised>, NotDone> {
    let messages = format!("/channels/{}/messages", channel.id);
    let (oldest, newest) = (
        format!("{messages}?limit=20&after=0"),
        format!("{messages}?limit=50"),
    );
    let (oldest, mut newest) =
        tokio::try_join!(as_bot::<Vec<Value>>(&oldest), as_bot::<Vec<Value>>(&newest),)?;
    newest.retain(|message| !oldest.iter().any(|known| known["id"] == message["id"]));

    let mut excluded = HashSet::from([server.id().to_string()]);
    excluded.extend(server.channels.iter().map(|channel| channel.id.clone()));
    excluded.extend(server.roles.iter().map(|role| role.id.clone()));
    excluded.extend(bots_in(&oldest));
    excluded.extend(bots_in(&newest));

    let read = |messages: &[Value]| {
        let mut read: Vec<Said> = messages.iter().filter_map(read_message).collect();
        read.sort_by_key(|message| message.at);
        read
    };
    let state = channel.thread_metadata.as_ref();
    let facts = Facts {
        name: &channel.name,
        parent_name: parent_of(server, channel).map(|parent| parent.name.as_str()),
        topic: channel.topic.as_deref().filter(|_| !channel.is_thread()),
        is_archived: state.is_some_and(|state| state.archived || state.locked),
        let_in: members_let_in(server, channel, &excluded).await?,
        first: read(&oldest),
        last: read(&newest),
        excluded,
    };
    Ok(recognise(&facts, is_chosen))
}
