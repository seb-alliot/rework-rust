//! The filters each message goes through, one after the other: the first that deals with it
//! ends there. The captcha comes first: nothing stays in its channel. A link that is known
//! for a scam, or a picture the server refuses, comes before the anti-spam, which only weighs
//! signs.
// Bot: events/raidProtection.ts, `MessageCreate`.
use runique::prelude::tokio;
use twilight_model::gateway::{event::Event, payload::incoming::MessageCreate};

use crate::{
    captcha::answers,
    files, other_servers,
    pictures::{self, sources},
    scams, settings, spam,
};
use discord_automod::message_filters::{
    exemptions::server_with,
    posted::{Posted, author_of},
};
use discord_shared::{checks::failures::Failed, module::Heard};
use entities_protection::raid_protection_config::Model as Settings;

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    // Without a member, it comes from a webhook.
    if message.author.bot || message.member.is_none() {
        return Ok(());
    }
    let engine = &heard.engine;
    let (protection, spam) = tokio::try_join!(
        settings::recent(&engine.db, guild_id),
        spam::settings::of_server(&engine.db, guild_id),
    )?;
    let protection = (*protection).as_ref();
    if let Some(settings) = protection
        && answers::read(engine, settings, message).await?
    {
        return Ok(());
    }
    // A server that never set anything has its pictures looked at too.
    let saved = protection;
    let mut shown = if saved.is_none_or(|settings| settings.vision_enabled) {
        sources::shown_in(message)
    } else {
        Vec::new()
    };
    let protection = saved.filter(|settings| has_something_to_judge(message, settings));
    let spam = (*spam).as_ref().filter(|settings| settings.enabled);
    if protection.is_none() && spam.is_none() && shown.is_empty() {
        return Ok(());
    }
    let Some(author) = author_of(message) else {
        return Ok(());
    };
    let channel_id = message.channel_id.to_string();
    let server = server_with(guild_id, &channel_id).await?;
    let Some(server) = (*server).as_ref() else {
        return Ok(());
    };
    let posted = Posted {
        engine,
        guild_id,
        server,
        message,
        author: &author,
        channel_id: &channel_id,
    };
    if let Some(settings) = protection
        && (other_servers::refuse(&posted, settings).await
            || files::refuse(&posted, settings).await?)
    {
        return Ok(());
    }
    if other_servers::is_free(server, &author) {
        shown.clear();
    }
    if !shown.is_empty() && pictures::refuse(&posted, saved, shown).await {
        return Ok(());
    }
    if let Some(settings) = protection
        && scams::refuse(&posted, settings).await
    {
        return Ok(());
    }
    if let Some(settings) = spam {
        spam::judge_message(&posted, settings).await;
    }
    Ok(())
}

/// Whether one of the filters that follow the protection of the server is on. The rules of
/// the files are by channel: only a message with files tells.
fn has_something_to_judge(message: &MessageCreate, settings: &Settings) -> bool {
    let mut forwarded = message.message_snapshots.iter();
    settings.scam_filter_enabled
        || other_servers::is_on(settings)
        || !message.attachments.is_empty()
        || forwarded.any(|forwarded| !forwarded.message.attachments.is_empty())
}
