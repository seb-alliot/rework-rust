//! The transcript of a channel: everything said there, kept as Discord tells it.
// Bot: transcriptService.ts, `generateTranscript`; transcriptData.ts.
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::NotDone;
use crate::{
    handling::live_conversation, records::journal::timestamp, setup::settings::TicketSettings,
};
use base_bot::told::after_write::{TICKET_TRANSCRIPT, tell_bot_about};
use base_database::{data_server::data_server_of, db::now};
use base_discord::{requests::api::as_bot, server_content::channels::Found};
use base_settings::SETTINGS;
use base_writing::sent_values::date_in;
use entities_support::{ticket, transcript};

const PAGE: usize = 100;

/// What a transcript is of: a ticket, or some messages of a channel.
pub const TICKET: &str = "ticket";
pub const MESSAGES: &str = "messages";

/// The page of a transcript, to give away.
pub fn address_of(transcript_id: &str) -> String {
    format!("{}/transcripts/{transcript_id}", SETTINGS.dashboard_url)
}

/// What a transcript leaves out of its ticket: what was said once closed, when the
/// server doesn't want it.
// Bot: ticketTranscriptOptions.ts, `ticketTranscriptFilter`.
pub(super) struct Kept {
    until: Option<NaiveDateTime>,
    without: Vec<(NaiveDateTime, NaiveDateTime)>,
}

impl Kept {
    pub fn of(ticket: &ticket::Model, settings: &TicketSettings) -> Self {
        let is_until_closed = settings.ticket_transcript_end == "CLOSE";
        let spans = ticket.closed_spans.as_array();
        let spans = spans.filter(|_| settings.ticket_transcript_skip_closed);
        let spans = spans.into_iter().flatten().filter_map(|span| {
            let end = |name: &str| span[name].as_str().and_then(date_in);
            Some((end("from")?, end("to")?))
        });
        Self {
            until: ticket.closed_at.filter(|_| is_until_closed),
            without: spans.collect(),
        }
    }

    fn holds(&self, message: &Value) -> bool {
        let Some(at) = date_of(message) else {
            return true;
        };
        self.until.is_none_or(|until| at <= until)
            && !self.without.iter().any(|(from, to)| at > *from && at < *to)
    }
}

/// Writes the transcript of the channel of a ticket; gives its identifier. To call while
/// the ticket still has its channel.
pub(super) async fn write(
    db: &ADb,
    channel: &Found,
    ticket: &ticket::Model,
    settings: &TicketSettings,
) -> Result<String, NotDone> {
    let kept = Kept::of(ticket, settings);
    // The channel may be on the server of the staff.
    let guild_id = channel.guild_id.as_deref().unwrap_or(&ticket.guild_id);
    let written = write_some(db, channel, guild_id, |message| kept.holds(message)).await?;

    // The copy to the storage of the server, which only the bot knows how to make.
    let about = json!({ "transcriptId": written, "ticketId": ticket.id });
    tell_bot_about(guild_id, TICKET_TRANSCRIPT, about);
    Ok(written)
}

/// Writes what was said in the channel, for the messages it `keeps`.
pub(crate) async fn write_some(
    db: &ADb,
    channel: &Found,
    guild_id: &str,
    keeps: impl Fn(&Value) -> bool,
) -> Result<String, NotDone> {
    let mut messages = everything_in(&channel.id).await?;
    messages.retain(|message| keeps(message));
    write_these(db, channel, guild_id, TICKET, (&messages, &[])).await
}

/// Writes a transcript of these `messages` of the channel, as Discord describes them
/// and the oldest first, and which of them were deleted since; gives its identifier.
/// `kind` is [`TICKET`] or [`MESSAGES`].
// Bot: transcriptService.ts, `generateTranscriptFromMessages`.
pub async fn write_these(
    db: &ADb,
    channel: &Found,
    guild_id: &str,
    kind: &str,
    (messages, deleted): (&[Value], &[String]),
) -> Result<String, NotDone> {
    let conversation = live_conversation::shown_in(guild_id, messages).await;
    fn of(message: Option<&Value>) -> Option<&str> {
        message?["id"].as_str()
    }
    let (first, last) = (messages.first(), messages.last());
    let mut data = json!({
        "version": 1,
        "guildId": guild_id,
        "channel": { "id": channel.id, "name": channel.name, "topic": channel.topic },
        "generatedAt": timestamp(now()),
        "messages": conversation.messages,
        "entities": conversation.entities,
        "authors": conversation.authors,
    });
    if !deleted.is_empty() {
        data["deletedMessageIds"] = json!(deleted);
    }
    let written = transcript::ActiveModel {
        guild_id: Set(data_server_of(db, guild_id, transcript::Entity).await),
        channel_id: Set(channel.id.clone()),
        channel_name: Set(channel.name.clone()),
        format: Set("json".to_string()),
        kind: Set(kind.to_string()),
        data: Set(Some(data)),
        message_count: Set(i32::try_from(messages.len()).ok()),
        start_message_id: Set(of(first).map(str::to_string)),
        end_message_id: Set(of(last).map(str::to_string)),
        start_time: Set(first.and_then(date_of)),
        end_time: Set(last.and_then(date_of)),
        ..<transcript::ActiveModel as Default>::default()
    };
    Ok(written.insert(db).await?.id)
}

/// Writes the transcript of `messages` picked in the channel, `deleted` being those that
/// aren't there any more. When the channel is a ticket's, the server gets its copy too.
pub async fn write_picked(
    db: &ADb,
    channel: &Found,
    guild_id: &str,
    messages: &[Value],
    deleted: &[String],
) -> Result<String, NotDone> {
    let written = write_these(db, channel, guild_id, MESSAGES, (messages, deleted)).await?;
    let of_channel = search!(ticket::Entity => ChannelId eq channel.id.as_str())
        .first(db)
        .await?;
    if let Some(ticket) = of_channel {
        let about = json!({ "transcriptId": written, "ticketId": ticket.id });
        tell_bot_about(guild_id, TICKET_TRANSCRIPT, about);
    }
    Ok(written)
}

/// The names of the members, the roles and the channels `messages` mention, by kind and
/// by identifier.
pub async fn names_in(guild_id: &str, messages: &[Value]) -> Value {
    live_conversation::shown_in(guild_id, messages)
        .await
        .entities
}

fn date_of(message: &Value) -> Option<NaiveDateTime> {
    message["timestamp"].as_str().and_then(date_in)
}

/// Every message of the channel, the oldest first.
async fn everything_in(channel_id: &str) -> Result<Vec<Value>, NotDone> {
    let mut messages: Vec<Value> = Vec::new();
    loop {
        let before = messages.last().and_then(|message| message["id"].as_str());
        let before = before.map_or_else(String::new, |id| format!("&before={id}"));
        let path = format!("/channels/{channel_id}/messages?limit={PAGE}{before}");
        let page: Vec<Value> = as_bot(&path).await?;
        let is_last = page.len() < PAGE;
        messages.extend(page);
        if is_last {
            messages.reverse();
            return Ok(messages);
        }
    }
}
