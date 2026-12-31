//! `/transcript generer`: from a moment, a message or a number of messages, up to another.
use runique::prelude::{serde_json::Value, *};

use super::{reading, text_channel};
use base_database::db::now;
use base_discord::{requests::messages::Message, server_content::channels::Found};
use discord_shared::{
    language::{said, said_with},
    screens::embeds::{failure, success},
    sending::calls::CommandCall,
    written_time::{self, Delay},
};
use guild_planning_reminders::repeat::zone_on;
use guild_tickets::cycle::{
    NotDone,
    ending::transcript_writing::{address_of, write_picked},
};

const USUAL_COUNT: usize = 100;

/// What stands in the way, as the member is told; what broke is for the logs.
enum Stopped {
    Refused(String),
    Broken(NotDone),
}

impl<E: Into<NotDone>> From<E> for Stopped {
    fn from(error: E) -> Self {
        Self::Broken(error.into())
    }
}

pub(super) async fn generate(call: &CommandCall, guild_id: &str) -> Message {
    let lang = call.lang;
    match written(call, guild_id).await {
        Ok((count, link)) => {
            let values = [("count", count.as_str()), ("publicLink", link.as_str())];
            let told = said_with(lang, "b4_transcript_generated_desc", &values);
            let title = said(lang, "b4_transcript_generated_title");
            Message::embed(success(lang, &title, told).await)
        }
        Err(Stopped::Refused(why)) => Message::text(why),
        Err(Stopped::Broken(why)) => {
            tracing::error!(%why, guild_id, "transcription non générée");
            let title = said(lang, "b4_transcript_error_title");
            let told = said(lang, "b4_transcript_error_desc");
            Message::embed(failure(lang, &title, told).await)
        }
    }
}

/// How many messages it holds, and its address.
async fn written(call: &CommandCall, guild_id: &str) -> Result<(String, String), Stopped> {
    let refused = |name: &str| Stopped::Refused(said(call.lang, name));
    let channel = text_channel(call).await?;
    let channel = channel.ok_or_else(|| refused("b4_transcript_text_channel_only"))?;

    let count = call.integer("nombre");
    let (since, first) = (call.text("temps"), call.text("message_id"));
    let (until, last) = (call.text("jusqua_temps"), call.text("jusqua_message_id"));
    let starts = [count.is_some(), since.is_some(), first.is_some()];
    if starts.into_iter().filter(|is_given| *is_given).count() > 1 {
        return Err(refused("b4_transcript_one_start_option"));
    }
    if until.is_some() && last.is_some() {
        return Err(refused("b4_transcript_one_end_option"));
    }

    let first = message_in(call, &channel, first, "start", "messageId").await?;
    let last = message_in(call, &channel, last, "end", "jusquaMessageId").await?;
    let first = first.or(moment_in(call, guild_id, since, "start").await?);
    let last = last.or(moment_in(call, guild_id, until, "end").await?);

    let messages = match first {
        Some(first) => {
            // Given the other way round, they are put back in order.
            let last = last.unwrap_or(u64::MAX);
            let (first, last) = (Ord::min(first, last), Ord::max(first, last));
            reading::from(&channel.id, first, Some(last), None).await?
        }
        None => {
            let count = count.and_then(|count| usize::try_from(count).ok());
            reading::up_to(&channel.id, last, count.unwrap_or(USUAL_COUNT)).await?
        }
    };
    if messages.is_empty() {
        return Err(refused("b4_transcript_no_messages"));
    }
    Ok(kept(&call.engine.db, &channel, guild_id, &messages).await?)
}

/// Writes the transcript of `messages`; gives how many there are, and its address.
pub(super) async fn kept(
    db: &ADb,
    channel: &Found,
    guild_id: &str,
    messages: &[Value],
) -> Result<(String, String), NotDone> {
    let id = write_picked(db, channel, guild_id, messages, &[]).await?;
    Ok((messages.len().to_string(), address_of(&id)))
}

/// The message `written` names: `end` is `start` or `end`, and `name` what the text calls it.
async fn message_in(
    call: &CommandCall,
    channel: &Found,
    written: Option<&str>,
    end: &str,
    name: &str,
) -> Result<Option<u64>, Stopped> {
    let Some(written) = written else {
        return Ok(None);
    };
    if let Ok(id) = written.trim().parse()
        && reading::is_there(&channel.id, id).await?
    {
        return Ok(Some(id));
    }
    let key = format!("b4_transcript_{end}_msg_not_found");
    Err(Stopped::Refused(said_with(
        call.lang,
        &key,
        &[(name, written)],
    )))
}

/// The moment `written` tells, on the clocks of the server, or that long ago.
async fn moment_in(
    call: &CommandCall,
    guild_id: &str,
    written: Option<&str>,
    end: &str,
) -> Result<Option<u64>, Stopped> {
    let Some(written) = written else {
        return Ok(None);
    };
    let zone = zone_on(&call.engine.db, guild_id).await?;
    match written_time::read(written, zone, now(), Delay::Ago) {
        Some(moment) => Ok(Some(reading::id_at(moment))),
        None => {
            let key = format!("b4_transcript_invalid_{end}_format");
            Err(Stopped::Refused(said(call.lang, &key)))
        }
    }
}
