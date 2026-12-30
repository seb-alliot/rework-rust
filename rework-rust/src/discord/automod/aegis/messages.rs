//! The messages of the members, as they are written and corrected.
// Bot: aegis.module.ts, `onMessage`, `onMessageUpdate`, `buildMessageJob`.
use std::sync::{LazyLock, Mutex, PoisonError};

use runique::prelude::Utc;
use twilight_model::{
    channel::message::{Message, MessageType},
    gateway::event::Event,
};

use super::{
    api,
    queue::{self, Job, Purpose, Source},
    scope::{Place, is_member_left_alone},
    settings::{self, Settings},
    text::{excerpt, fingerprint, prepare},
};
use crate::{
    message_filters::{exemptions::server_with, posted::author_of},
    refused,
};
use base_discord::server_content::server;
use discord_shared::{failures::Failed, module::Heard, recent_memory::RecentMemory};

/// What a detection keeps of a message.
pub const LONGEST_EXCERPT: usize = 500;
/// Past it, a message whose text isn't remembered was corrected before: only its links or
/// its pin changed.
const JUST_EDITED_SECONDS: i64 = 60;

/// The texts as they were last, for the corrections that change nothing.
static LAST_TEXTS: LazyLock<Mutex<RecentMemory<String>>> = LazyLock::new(Mutex::default);

/// Remembers the text of the message; gives the one it had.
fn replace_text(message: &Message) -> Option<String> {
    let id = message.id.get();
    let mut texts = LAST_TEXTS.lock().unwrap_or_else(PoisonError::into_inner);
    let before = texts.get(id).cloned();
    texts.insert(id, fingerprint(&message.content));
    before
}

fn is_of_a_human(message: &Message) -> bool {
    let is_written = matches!(
        message.kind,
        MessageType::Regular
            | MessageType::Reply
            | MessageType::ChatInputCommand
            | MessageType::ContextMenuCommand
    );
    is_written && !message.author.bot && message.webhook_id.is_none()
}

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let Some(guild_id) = heard.guild_id.as_deref() else {
        return Ok(());
    };
    match &heard.event {
        Event::MessageCreate(message) => on_written(heard, guild_id, message).await,
        Event::MessageUpdate(message) => on_corrected(heard, guild_id, message).await,
        _ => Ok(()),
    }
}

async fn on_written(heard: &Heard, guild_id: &str, message: &Message) -> Result<(), Failed> {
    if !is_of_a_human(message) {
        return Ok(());
    }
    let Some(settings) = settings::to_send(&heard.engine.db, guild_id).await? else {
        return Ok(());
    };
    if !api::is_set() {
        return Ok(());
    }
    if settings.enabled && settings.analyze_edits {
        replace_text(message);
    }
    send(heard, guild_id, message, &settings, Source::Message).await
}

async fn on_corrected(heard: &Heard, guild_id: &str, message: &Message) -> Result<(), Failed> {
    let Some(edited_at) = message.edited_timestamp else {
        return Ok(());
    };
    if !is_of_a_human(message) {
        return Ok(());
    }
    let settings = settings::when_on(&heard.engine.db, guild_id).await?;
    let Some(settings) = settings.filter(|settings| settings.analyze_edits) else {
        return Ok(());
    };
    if !api::is_set() {
        return Ok(());
    }
    let is_same = match replace_text(message) {
        Some(before) => before == fingerprint(&message.content),
        None => Utc::now().timestamp() - edited_at.as_secs() > JUST_EDITED_SECONDS,
    };
    if is_same {
        return Ok(());
    }
    send(heard, guild_id, message, &settings, Source::Edit).await
}

/// Puts the message in the queue, unless there is nothing to score or it isn't to be.
async fn send(
    heard: &Heard,
    guild_id: &str,
    message: &Message,
    settings: &Settings,
    source: Source,
) -> Result<(), Failed> {
    let Some(text) = prepare(&message.content) else {
        return Ok(());
    };
    let engine = &heard.engine;
    let channel_id = message.channel_id.to_string();
    let server = server_with(guild_id, &channel_id).await?;
    let Some(server) = (*server).as_ref() else {
        return Ok(());
    };
    let place = Place::of(server, &channel_id);
    if !place.is_looked_at(&engine.db, settings).await? {
        return Ok(());
    }
    let is_exempt = is_exempt(heard, message, &place, settings).await?;
    if is_exempt && !settings.analyze_exempt {
        return Ok(());
    }
    let is_message = source == Source::Message;
    let job = Job {
        source,
        purpose: Purpose::Live,
        guild_id: guild_id.to_string(),
        channel_id: channel_id.clone(),
        counted_in: place.counted_in().to_string(),
        message_id: Some(message.id.to_string()),
        author_id: message.author.id.to_string(),
        text,
        excerpt: excerpt(&message.content, LONGEST_EXCERPT),
        target_id: target_of(message),
        is_exempt,
        is_counted: is_message && settings::is_counted(engine, guild_id).await,
        at: Utc::now().timestamp_millis(),
    };
    queue::add(engine, job).await;
    Ok(())
}

async fn is_exempt(
    heard: &Heard,
    message: &Message,
    place: &Place<'_>,
    settings: &Settings,
) -> Result<bool, Failed> {
    let db = &heard.engine.db;
    if place.is_left_alone(db, settings).await? {
        return Ok(true);
    }
    let server = place.server;
    if let Some(author) = author_of(message) {
        return Ok(is_member_left_alone(db, server, &author, settings).await?);
    }
    let author_id = message.author.id.to_string();
    let author = server::member(server.id(), &author_id).await;
    let author = author.map_err(refused)?;
    let Some(author) = (*author).as_ref() else {
        return Ok(false);
    };
    Ok(is_member_left_alone(db, server, author, settings).await?)
}

/// The author of the message answered to, else the only member mentioned.
fn target_of(message: &Message) -> Option<String> {
    let author_id = message.author.id;
    let answered = message.referenced_message.as_ref().map(|to| &to.author);
    if let Some(answered) = answered.filter(|user| !user.bot && user.id != author_id) {
        return Some(answered.id.to_string());
    }
    let mut mentioned = message
        .mentions
        .iter()
        .filter(|user| !user.bot && user.id != author_id)
        .map(|user| user.id);
    let first = mentioned.next()?;
    mentioned.all(|id| id == first).then(|| first.to_string())
}
