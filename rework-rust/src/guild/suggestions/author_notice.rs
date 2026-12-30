//! Telling the author what the staff decided: in private when the server wants it, and in
//! the thread of the suggestion when it has one.
use runique::{prelude::*, translation::Lang};

use super::status::Status;
use base_discord::{
    requests::messages::{self, Embed, Mentions, Message},
    server_content::{channels, emojis::Emojis, server},
};
use base_writing::sent_values::{cut_text, length};
use entities_community_life::suggestion::Model;

/// Discord refuses a longer field.
const LONGEST_FIELD: usize = 1024;

fn shortened(text: &str) -> String {
    if length(text) <= LONGEST_FIELD {
        return text.to_string();
    }
    format!("{}…", cut_text(text, LONGEST_FIELD - 1))
}

fn filled(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|text| !text.is_empty())
}

fn notice(
    guild_id: &str,
    server_name: &str,
    suggestion: &Model,
    lang: Lang,
    emojis: &Emojis,
) -> Message {
    let status = Status::saved(&suggestion.status);
    let word = |key: &str| lang.get(&format!("bot.b5_suggestion_notice_{key}"));
    let about = filled(suggestion.title.as_deref()).map_or_else(
        || emojis.draw(&suggestion.content),
        |title| title.to_string(),
    );
    let mut fields = vec![(word("content").into_owned(), shortened(&about), false)];
    if let Some(response) = filled(suggestion.response_text.as_deref()) {
        fields.push((word("response").into_owned(), shortened(response), false));
    }
    let set = |id: &Option<String>| id.clone().filter(|id| !id.is_empty());
    let message = set(&suggestion.channel_id).zip(set(&suggestion.message_id));
    Message::embed(Embed {
        title: word("title").replace("{server}", server_name),
        url: message.map(|(channel_id, message_id)| {
            format!("https://discord.com/channels/{guild_id}/{channel_id}/{message_id}")
        }),
        description: Some(word(status.key()).into_owned()),
        color: status.color(),
        fields,
        ..Embed::default()
    })
}

/// Nothing is told of a suggestion put back to wait. An author whose private messages are
/// closed is mentioned in the thread instead.
pub(crate) async fn tell_author(
    guild_id: &str,
    suggestion: &Model,
    lang: Lang,
    notify_author: bool,
) {
    let thread_id = suggestion.thread_id.as_deref();
    let thread_id = thread_id.filter(|id| !id.is_empty());
    if Status::saved(&suggestion.status) == Status::Pending
        || (!notify_author && thread_id.is_none())
    {
        return;
    }
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let name = server.map_or("", |server| server.name.as_str());
    let author = suggestion.user_id.as_str();

    let emojis = Emojis::of_discord().await;
    let mut is_told = false;
    if notify_author {
        let sent_from = lang.get("bot.y3_patch_sent_from").replace("{server}", name);
        let notice = notice(guild_id, name, suggestion, lang, &emojis);
        is_told = messages::tell(author, notice, &sent_from).await.is_ok();
    }
    let Some(thread_id) = thread_id else {
        return;
    };
    let thread = channels::read(thread_id).await.ok().flatten();
    if !thread.is_some_and(|thread| thread.is_thread()) {
        return;
    }
    let mut message = notice(guild_id, name, suggestion, lang, &emojis);
    if notify_author && !is_told {
        message.content = Some(format!("<@{author}>"));
        message.mentions = Mentions::Only {
            users: vec![author.to_string()],
            roles: Vec::new(),
        };
    }
    if let Err(error) = messages::post(thread_id, &message).await {
        tracing::warn!(%error, thread_id, "décision non publiée dans le fil de la suggestion");
    }
}
