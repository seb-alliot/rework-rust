//! What the messages and the reactions of the members hold, as they come
//! (`contentStatsTracker.ts`): figures, never a text. What happens in a thread counts for
//! its channel.
pub mod analysis;
mod links;
mod markdown;
mod patterns;
mod recent_messages;
pub mod recording;

use twilight_model::{
    channel::{
        ChannelType,
        message::{EmojiReactionType, MessageFlags, MessageReferenceType, MessageType},
    },
    gateway::{GatewayReaction, event::Event, payload::incoming::MessageCreate},
};

use self::{
    analysis::{Attachment, Posted, StickerOrigin, UsedSticker, analyse},
    recent_messages::Written,
    recording::record,
};
use crate::{
    asset_sources::{self, Kind, Sighting, servers},
    consent,
    waiting::{ItemKind, Moment, Place, count},
};
use discord_shared::{checks::failures::Failed, messages::places, module::Heard};

/// The others tell of something Discord did: a pin, an arrival.
pub fn is_written(kind: MessageType) -> bool {
    matches!(
        kind,
        MessageType::Regular
            | MessageType::Reply
            | MessageType::ChatInputCommand
            | MessageType::ContextMenuCommand
    )
}

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let Some(guild) = message.guild_id.map(|id| id.get()) else {
        return Ok(());
    };
    if message.author.bot {
        return Ok(());
    }
    let member = message.author.id.get();
    let moment = Moment::of(message.timestamp);
    let written = Written {
        author: member,
        moment,
    };
    recent_messages::remember(message.id.get(), written);
    if !is_written(message.kind)
        || message.webhook_id.is_some()
        || !consent::is_given(&heard.engine, guild_id).await
    {
        return Ok(());
    }

    let own_channel = message.channel_id.get();
    let channel = places::counted_in(own_channel, message.channel_type).await;
    let is_in_thread = message
        .channel_type
        .map_or(channel != own_channel, ChannelType::is_thread);
    // Its own emojis are only needed to tell those used.
    let has_some = !message.sticker_items.is_empty() || recording::has_emoji(&message.content);
    let server = if has_some {
        servers::read(guild).await
    } else {
        None
    };
    let mut posted = described(message);
    posted.is_in_thread = is_in_thread;
    for sticker in &message.sticker_items {
        let id = sticker.id.to_string();
        let origin = if server
            .as_ref()
            .is_some_and(|server| server.has_sticker(&id))
        {
            StickerOrigin::Own
        } else if asset_sources::is_official(&id).await {
            StickerOrigin::Official
        } else {
            StickerOrigin::External
        };
        let name = sticker.name.clone();
        posted.stickers.push(UsedSticker { id, name, origin });
    }
    let analysis = analyse(posted, |id| {
        server.as_ref().is_some_and(|server| server.has_emoji(id))
    });
    let place = Place {
        guild,
        channel,
        member,
    };
    asset_sources::note(recording::sightings(&analysis, guild));
    count(&heard.engine, |waiting| {
        record(waiting, analysis, place, moment);
    });
    Ok(())
}

/// What the message says of itself.
fn described(message: &MessageCreate) -> Posted<'_> {
    let reference = message.reference.as_ref();
    let is_forward =
        reference.is_some_and(|reference| reference.kind == MessageReferenceType::Forward);
    let attachments = message.attachments.iter().map(|file| Attachment {
        name: file.filename.clone(),
        content_type: file.content_type.clone().unwrap_or_default(),
    });
    Posted {
        content: &message.content,
        attachments: attachments.collect(),
        is_voice: message
            .flags
            .is_some_and(|flags| flags.contains(MessageFlags::IS_VOICE_MESSAGE)),
        has_poll: message.poll.is_some(),
        is_forward,
        is_reply: reference.is_some() && !is_forward,
        ..Posted::default()
    }
}

/// Only the first change of a message counts. Discord also sends one when it adds the
/// preview of a link: that one has no date.
pub async fn on_edit(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageUpdate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let Some(guild) = message.guild_id.map(|id| id.get()) else {
        return Ok(());
    };
    if message.edited_timestamp.is_none() {
        return Ok(());
    }
    let Some(written) = recent_messages::first_edit(message.id.get()) else {
        return Ok(());
    };
    if !consent::is_given(&heard.engine, guild_id).await {
        return Ok(());
    }
    let place = Place {
        guild,
        channel: places::counted_in(message.channel_id.get(), None).await,
        member: written.author,
    };
    count(&heard.engine, |waiting| {
        waiting.content_day(place, written.moment).style_edited += 1;
    });
    Ok(())
}

pub async fn on_reaction(heard: &Heard) -> Result<(), Failed> {
    match &heard.event {
        Event::ReactionAdd(added) => return add_reaction(heard, added).await,
        Event::ReactionRemove(gone) => recent_messages::take_off_reaction(gone.message_id.get()),
        Event::ReactionRemoveAll(gone) => recent_messages::take_off_all(gone.message_id.get()),
        _ => {}
    }
    Ok(())
}

async fn add_reaction(heard: &Heard, reaction: &GatewayReaction) -> Result<(), Failed> {
    let (Some(guild_id), Some(guild)) = (&heard.guild_id, reaction.guild_id) else {
        return Ok(());
    };
    let guild = guild.get();
    let message = reaction.message_id.get();
    // Those of bots count for the message only: a member coming after isn't the first.
    let first_of = recent_messages::add_reaction(message);
    let is_bot = reaction.member.as_ref().is_some_and(|one| one.user.bot);
    if is_bot || !consent::is_given(&heard.engine, guild_id).await {
        return Ok(());
    }
    let place = Place {
        guild,
        channel: places::counted_in(reaction.channel_id.get(), None).await,
        member: reaction.user_id.get(),
    };
    let (kind, key) = match &reaction.emoji {
        EmojiReactionType::Unicode { name } => {
            (ItemKind::ReactionUnicode, name.replace('\u{FE0F}', ""))
        }
        EmojiReactionType::Custom { animated, id, name } => {
            let id = id.to_string();
            let server = servers::read(guild).await;
            let is_own = server.is_some_and(|server| server.has_emoji(&id));
            asset_sources::note(vec![Sighting {
                kind: Kind::Emoji,
                id: id.clone(),
                name: name.clone().unwrap_or_else(|| "emoji".to_string()),
                is_animated: *animated,
                owner: is_own.then_some(guild),
                is_official: false,
            }]);
            let kind = if is_own {
                ItemKind::ReactionGuild
            } else {
                ItemKind::ReactionExternal
            };
            (kind, id)
        }
    };
    if key.is_empty() {
        return Ok(());
    }
    if first_of.is_some() {
        recent_messages::mark_reaction(message);
    }
    let now = Moment::now();
    count(&heard.engine, |waiting| {
        let day = waiting.content_day(place, now);
        match kind {
            ItemKind::ReactionUnicode => day.react_unicode += 1,
            ItemKind::ReactionGuild => day.react_guild += 1,
            _ => day.react_external += 1,
        }
        waiting.add_item(place, kind, &key, now);
        // Counted the day of the message, for who wrote it.
        if let Some(written) = first_of {
            let author = Place {
                member: written.author,
                ..place
            };
            waiting.content_day(author, written.moment).reacted_messages += 1;
        }
    });
    Ok(())
}
