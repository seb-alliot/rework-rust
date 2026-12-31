//! `POST /sanctions/reports/discord-transcripts`: one transcript for each channel of the
//! messages picked, for the report of a sanction.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{
    MOST_MESSAGES,
    discord_reading::{as_on_discord, is_by, still_there},
    sanction_for,
};
use base_discord::{
    DiscordError,
    rights::permissions::{READ_MESSAGE_HISTORY, VIEW_CHANNEL},
    server_content::{
        channels::{self, Found},
        server::{self, kind},
    },
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{date_in, text};
use entities_measures::message_log;
use entities_sanctions::sanction;
use guild_core::{
    access::{InGuild, Own},
    journal,
};
use guild_moderation::written_reports::evidence_files::moderating;
use guild_tickets::cycle::ending::transcript_writing::{address_of, write_picked};

/// The messages picked in a channel.
pub struct Selection {
    pub channel_id: String,
    pub message_ids: Vec<String>,
}

/// A transcript written.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Written {
    pub channel_id: String,
    pub channel_name: String,
    pub url: String,
    pub count: usize,
}

/// A channel without its transcript, and why.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Refused {
    pub channel_id: String,
    pub error: String,
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let selections = sent["selections"].as_array().into_iter().flatten();
    let selections = selections.map(|selection| {
        let ids = selection["messageIds"].as_array().into_iter().flatten();
        let ids = ids.filter_map(Value::as_str).map(str::to_string);
        Selection {
            channel_id: text(selection.get("channelId")).to_string(),
            message_ids: ids.collect(),
        }
    });
    let sanction_id = text(sent.get("sanctionId"));
    let (written, refused) =
        transcribe(&engine, &member, sanction_id, selections.collect()).await?;
    Ok(Json(json!({ "results": written, "errors": refused })).into_response())
}

/// Writes the transcripts of the messages picked, those of the sanctioned only.
pub async fn transcribe(
    engine: &AEngine,
    member: &InGuild,
    sanction_id: &str,
    selections: Vec<Selection>,
) -> Result<(Vec<Written>, Vec<Refused>), Failure> {
    let db = &engine.db;
    moderating(db, member).await?;
    if sanction_id.is_empty() {
        return Err(Failure::wrong("api.evidence_without_sanction"));
    }
    if selections.is_empty() {
        return Err(Failure::wrong("api.evidence_nothing_picked"));
    }
    let picked: usize = selections.iter().map(|one| one.message_ids.len()).sum();
    if picked > MOST_MESSAGES {
        return Err(Failure::wrong("api.evidence_too_many_messages"));
    }
    let sanction = sanction_for(db, member, sanction_id).await?;

    let (mut written, mut refused) = (Vec::new(), Vec::new());
    for selection in selections {
        let channel_id = selection.channel_id.clone();
        match transcribe_one(engine, member, &sanction, selection).await {
            Ok(one) => written.push(one),
            Err(why) => refused.push(Refused {
                channel_id: if channel_id.is_empty() {
                    "inconnu".to_string()
                } else {
                    channel_id
                },
                error: t(why).into_owned(),
            }),
        }
    }
    Ok((written, refused))
}

/// The transcript of a channel, or the text that says why there is none.
async fn transcribe_one(
    engine: &AEngine,
    member: &InGuild,
    sanction: &sanction::Model,
    selection: Selection,
) -> Result<Written, &'static str> {
    const FAILED: &str = "api.evidence_transcript_failed";
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    let mut ids = selection.message_ids;
    let mut seen = HashSet::new();
    ids.retain(|id| !id.trim().is_empty() && seen.insert(id.clone()));
    if selection.channel_id.is_empty() || ids.is_empty() {
        return Err("api.evidence_selection_invalid");
    }
    let channel = readable_channel(guild_id, &selection.channel_id).await?;

    let target_id = sanction.target_user_id.as_str();
    let mut messages = still_there(&channel.id, &ids).await;
    let there: HashSet<&str> = messages
        .iter()
        .filter_map(|message| message["id"].as_str())
        .collect();
    let missing: Vec<&str> = ids
        .iter()
        .map(String::as_str)
        .filter(|id| !there.contains(id))
        .collect();
    let gone = if missing.is_empty() {
        Vec::new()
    } else {
        search!(message_log::Entity =>
            GuildId eq guild_id, ChannelId eq channel.id.as_str(), AuthorId eq target_id,
            MessageId in (missing), DeletedAt not_null)
        .all(db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "messages supprimés non lus pour une preuve");
            FAILED
        })?
    };
    messages.retain(|message| is_by(message, target_id));
    if messages.is_empty() && gone.is_empty() {
        return Err("api.evidence_no_valid_message");
    }
    messages.extend(gone.iter().map(as_on_discord));
    messages.sort_by_cached_key(|message| message["timestamp"].as_str().and_then(date_in));
    let gone: Vec<String> = gone.into_iter().map(|kept| kept.message_id).collect();

    let id = write_picked(db, &channel, guild_id, &messages, &gone).await;
    let id = id.map_err(|error| {
        tracing::error!(%error, channel = channel.id, "transcription de preuve non écrite");
        FAILED
    })?;
    let count = messages.len();
    let details = format!(
        "Transcription {id} générée pour #{} ({count} messages, sanction {}).",
        channel.name, sanction.id,
    );
    let entry = journal::Entry {
        module: "Sanctions",
        action: "Génération transcription (preuve sanction)",
        details: &details,
        kind: "Manuel",
        channel_id: Some(&channel.id),
    };
    journal::note(db, member, entry).await;
    Ok(Written {
        url: address_of(&id),
        channel_id: channel.id,
        channel_name: channel.name,
        count,
    })
}

/// The channel, when it is a text one of the server whose past the bot reads.
async fn readable_channel(guild_id: &str, channel_id: &str) -> Result<Found, &'static str> {
    const UNREACHABLE: &str = "api.evidence_channel_closed";
    let unread = |error: DiscordError| {
        tracing::warn!(%error, channel_id, "salon d'une preuve non lu");
        UNREACHABLE
    };
    let found = channels::read(channel_id).await.map_err(unread)?;
    let found = found.filter(|found| found.guild_id.as_deref() == Some(guild_id));
    let found = found.ok_or("api.evidence_channel_unknown")?;
    if !matches!(found.kind, kind::TEXT | kind::ANNOUNCEMENT) {
        return Err("api.evidence_channel_kind");
    }
    let known = server::server(guild_id).await.map_err(unread)?;
    let bot_id = server::bot_id().await.map_err(unread)?;
    let bot = server::member(guild_id, &bot_id).await.map_err(unread)?;
    let needed = VIEW_CHANNEL | READ_MESSAGE_HISTORY;
    match ((*known).as_ref(), (*bot).as_ref()) {
        (Some(known), Some(bot)) if known.allows(channel_id, bot, needed) => Ok(found),
        _ => Err(UNREACHABLE),
    }
}
