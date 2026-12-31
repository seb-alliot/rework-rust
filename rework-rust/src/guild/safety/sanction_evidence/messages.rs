//! `GET /sanctions/reports/discord-messages`: the last messages of the sanctioned, in
//! all the channels the bot reads, with those deleted since.
use std::cmp::Reverse;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{
    MOST_MESSAGES,
    discord_reading::{AT_ONCE, deleted_of, latest_of, order_of},
    sanction_for,
    shown_message::{Names, deleted},
};
use base_discord::{
    requests::a_few_at_once,
    rights::permissions::{READ_MESSAGE_HISTORY, VIEW_CHANNEL},
    server_content::server::{self, kind},
};
use base_web::response::Failure;
use base_writing::sent_values::leading_number;
use guild_core::{access::InGuild, language};
use guild_tickets::cycle::ending::transcript_writing::names_in;

const USUAL_NUMBER: usize = 50;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    #[serde(default)]
    sanction_id: String,
    #[serde(default)]
    limit: String,
}

/// What was found in a channel.
struct Searched {
    id: String,
    name: String,
    messages: Vec<Value>,
    is_truncated: bool,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let most = leading_number(&asked.limit).map_or(USUAL_NUMBER, |most| {
        usize::try_from(most.max(1)).unwrap_or(MOST_MESSAGES)
    });
    let found = search(&engine, &member, &asked.sanction_id, most).await?;
    Ok(Json(found).into_response())
}

/// The last messages of who got the sanction `sanction_id`, `most` at the most.
pub async fn search(
    engine: &AEngine,
    member: &InGuild,
    sanction_id: &str,
    most: usize,
) -> Result<Value, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    let sanction_id = sanction_id.trim();
    if sanction_id.is_empty() {
        return Err(Failure::wrong("api.evidence_without_sanction"));
    }
    let most = most.clamp(1, MOST_MESSAGES);
    let sanction = sanction_for(db, member, sanction_id).await?;
    let target_id = sanction.target_user_id.as_str();

    let channels = readable_channels(guild_id).await?;
    let searched = channels.len();
    let asked = channels.into_iter().map(|(id, name)| {
        let target_id = target_id.to_string();
        async move {
            match latest_of(&id, &target_id, most).await {
                Ok((messages, is_truncated)) => Some(Searched {
                    id,
                    name,
                    messages,
                    is_truncated,
                }),
                Err(error) => {
                    tracing::warn!(%error, channel = id, "messages d'un salon non lus");
                    None
                }
            }
        }
    });
    let read = a_few_at_once(AT_ONCE, asked.collect()).await;
    let mut read: Vec<Searched> = read.into_iter().flatten().collect();
    let failed = searched - read.len();
    let truncated = read.iter().filter(|channel| channel.is_truncated).count();
    let kept = keep_newest(&mut read, most);

    let all: Vec<Value> = read
        .iter()
        .flat_map(|channel| channel.messages.iter().cloned())
        .collect();
    let names = Names {
        known: names_in(guild_id, &all).await,
        lang: language::spoken_on(db, guild_id).await,
    };
    let mut shown: Vec<ShownChannel> = read
        .into_iter()
        .map(|channel| ShownChannel {
            messages: channel
                .messages
                .iter()
                .map(|message| names.message(message))
                .collect(),
            id: channel.id,
            name: channel.name,
            is_truncated: Some(channel.is_truncated),
        })
        .collect();

    let gone = deleted_of(db, guild_id, target_id, most as u64).await?;
    for message in &gone {
        let there = shown
            .iter()
            .position(|channel| channel.id == message.channel_id);
        let place = there.unwrap_or_else(|| {
            shown.push(ShownChannel {
                id: message.channel_id.clone(),
                name: message.channel_name.clone(),
                messages: Vec::new(),
                is_truncated: None,
            });
            shown.len() - 1
        });
        shown[place].messages.push(deleted(message));
    }
    shown.sort_by_cached_key(|channel| channel.name.to_lowercase());
    Ok(json!({
        "targetTag": sanction.target_tag,
        "channels": shown,
        "messageCount": kept + gone.len(),
        "searchedChannelCount": searched,
        "failedChannelCount": failed,
        "truncatedChannelCount": truncated,
    }))
}

/// A channel with messages to pick.
#[derive(Serialize)]
struct ShownChannel {
    #[serde(rename = "channelId")]
    id: String,
    #[serde(rename = "channelName")]
    name: String,
    messages: Vec<Value>,
    /// Unknown for a channel only the journal of the messages knows.
    #[serde(rename = "truncated", skip_serializing_if = "Option::is_none")]
    is_truncated: Option<bool>,
}

/// The text channels whose past the bot reads: their identifier and their name.
async fn readable_channels(guild_id: &str) -> Result<Vec<(String, String)>, Failure> {
    let known = server::server(guild_id).await?;
    let Some(known) = (*known).as_ref() else {
        let why = t("api.discord_server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let bot = server::member(guild_id, &server::bot_id().await?).await?;
    let Some(bot) = (*bot).as_ref() else {
        return Ok(Vec::new());
    };
    let needed = VIEW_CHANNEL | READ_MESSAGE_HISTORY;
    let readable = known.channels.iter().filter(|channel| {
        matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT)
            && known.allows(&channel.id, bot, needed)
    });
    Ok(readable
        .map(|channel| (channel.id.clone(), channel.name.clone()))
        .collect())
}

/// Keeps the `most` newest messages of all the channels, and the channels that have
/// some; gives how many there are.
fn keep_newest(channels: &mut Vec<Searched>, most: usize) -> usize {
    let messages = channels.iter().flat_map(|channel| &channel.messages);
    let mut orders: Vec<u64> = messages.map(order_of).collect();
    orders.sort_by_key(|order| Reverse(*order));
    orders.truncate(most);
    if let Some(oldest) = orders.last() {
        for channel in &mut *channels {
            channel
                .messages
                .retain(|message| order_of(message) >= *oldest);
        }
    }
    channels.retain(|channel| !channel.messages.is_empty());
    orders.len()
}
