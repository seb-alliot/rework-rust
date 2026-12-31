//! The thread a rule opens on the message that triggered it.
use runique::prelude::serde_json::Value;

use super::messages::Triggered;
use base_discord::{
    DiscordError,
    rights::permissions::{CREATE_PUBLIC_THREADS, SEND_MESSAGES_IN_THREADS},
    server_content::{
        server::{self, bot_id},
        threads::{self, NewThread},
    },
};
use base_writing::sent_values::cut_text;
use discord_shared::language::{said, said_with};

const MINUTES_IN_A_DAY: u32 = 1440;
const LONGEST_NAME: usize = 100;
/// How much of the message its name shows.
const LONGEST_EXTRACT: usize = 40;

/// Opens it, named after `asked` when that is a text. Nothing is opened inside another
/// thread, nor where the bot may not.
pub async fn open(triggered: &Triggered<'_>, asked: &Value) -> Result<(), DiscordError> {
    if !may_open(triggered).await? {
        return Ok(());
    }
    let name = name_of(triggered, asked);
    let thread = NewThread {
        name: cut_text(&name, LONGEST_NAME),
        minutes_before_archive: Some(MINUTES_IN_A_DAY),
        ..NewThread::default()
    };
    let reason = said(triggered.lang, "x4_autoresponse_audit_thread");
    let (channel_id, message_id) = (&triggered.channel_id, &triggered.message_id);
    threads::open_on(channel_id, message_id, &thread, &reason).await?;
    Ok(())
}

async fn may_open(triggered: &Triggered<'_>) -> Result<bool, DiscordError> {
    let kind = triggered.message.channel_type;
    if kind.is_some_and(|kind| kind.is_thread()) {
        return Ok(false);
    }
    let (guild_id, channel_id) = (triggered.guild_id, triggered.channel_id.as_str());
    let mut server = server::server(guild_id).await?;
    let is_known = (*server)
        .as_ref()
        .is_some_and(|server| server.channel(channel_id).is_some());
    if !is_known {
        // It may have been created since.
        server = server::read_again(guild_id).await?;
    }
    let bot = server::member(guild_id, &bot_id().await?).await?;
    let (Some(server), Some(bot)) = (&*server, &*bot) else {
        return Ok(false);
    };
    let is_thread = server
        .channel(channel_id)
        .is_none_or(|channel| channel.is_thread());
    let needed = CREATE_PUBLIC_THREADS | SEND_MESSAGES_IN_THREADS;
    Ok(!is_thread && server.allows(channel_id, bot, needed))
}

/// After the message and its author, or after its embed when it has no text.
fn name_of(triggered: &Triggered<'_>, asked: &Value) -> String {
    let message = triggered.message;
    let mut author = triggered.shown_name();
    let mut text = on_one_line(&message.content);
    if text.is_empty()
        && let Some(embed) = message.embeds.first()
    {
        let description = embed.description.as_deref();
        let said = description.filter(|text| !text.is_empty());
        text = on_one_line(said.or(embed.title.as_deref()).unwrap_or_default());
        let named = embed.author.as_ref().map(|author| author.name.as_str());
        author = named.filter(|name| !name.is_empty()).unwrap_or(author);
    }
    let extract = cut_text(&text, LONGEST_EXTRACT);
    let values = [("author", author), ("content", extract)];
    match asked {
        Value::String(asked) => asked
            .replace("{user}", author)
            .replace("{content}", extract),
        _ if extract.is_empty() => {
            said_with(triggered.lang, "x4_autoresponse_thread_name", &values)
        }
        _ => said_with(
            triggered.lang,
            "x4_autoresponse_thread_name_content",
            &values,
        ),
    }
}

/// Each run of line breaks becomes a space.
fn on_one_line(text: &str) -> String {
    let lines = text.trim().split(['\n', '\r']);
    let lines: Vec<&str> = lines.filter(|line| !line.is_empty()).collect();
    lines.join(" ")
}
