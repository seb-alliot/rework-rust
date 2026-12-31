//! The threads the bot opens by itself (`autoThreadService.ts`): the first configuration of
//! the channel that accepts a message opens one on it. When none does, the first one that
//! says what to do of such a message is followed.
mod clean_content;
mod facts;
mod opening;
mod rejection;

use runique::prelude::*;
use twilight_model::{
    channel::{ChannelType, message::MessageFlags},
    gateway::{event::Event, payload::incoming::MessageCreate},
};

use base_discord::{
    DiscordError, Refusal,
    server_content::server::{self, Member, Server, bot_id, kind},
};
use discord_shared::{checks::failures::Failed, module::Heard};
use guild_channels::{
    management::pinned::recognised::is_pinned,
    threads::auto_threads::applied::{self, AutoThread},
};

/// A message of a channel where threads are opened, with what is known around it.
struct Received<'a> {
    engine: &'a AEngine,
    guild_id: &'a str,
    channel_id: &'a str,
    message_id: String,
    message: &'a MessageCreate,
    server: &'a Server,
    bot: &'a Member,
}

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    if crate::answers_interaction(message) || has_flag(message, MessageFlags::EPHEMERAL) {
        return Ok(());
    }
    let is_elsewhere = |kind: ChannelType| {
        !matches!(
            kind,
            ChannelType::GuildText | ChannelType::GuildAnnouncement
        )
    };
    if message.channel_type.is_some_and(is_elsewhere) {
        return Ok(());
    }

    let engine = &heard.engine;
    let channel_id = message.channel_id.to_string();
    let configs = applied::on_server(engine, guild_id).await?;
    let here: Vec<&AutoThread> = configs
        .iter()
        .filter(|config| config.channel_id() == channel_id)
        .collect();
    if here.is_empty() {
        return Ok(());
    }

    let bot_id = bot_id().await.map_err(Refusal::from)?;
    let is_own = message.author.id.to_string() == bot_id;
    let is_automated = message.author.bot || message.webhook_id.is_some();
    // Those of this bot may open one everywhere: the suggestions it posts want theirs.
    let is_tried = |config: &&AutoThread| !is_automated || is_own || config.chosen().allow_bots;
    let tried: Vec<&AutoThread> = here.iter().copied().filter(is_tried).collect();
    if tried.is_empty() {
        return Ok(());
    }
    let message_id = message.id.to_string();
    if is_automated {
        if is_own && rejection::is_warning(message, &message_id).await {
            return Ok(());
        }
        // Posted again and again, it would leave an empty thread each time.
        let webhook_id = message.webhook_id.map(|id| id.to_string());
        let webhook_id = webhook_id.as_deref();
        if (is_own || webhook_id.is_some())
            && is_pinned(engine, guild_id, &channel_id, &message_id, webhook_id).await?
        {
            return Ok(());
        }
    }

    let server = server_with(guild_id, &channel_id).await;
    let server = server.map_err(Refusal::from)?;
    let bot = server::member(guild_id, &bot_id).await;
    let bot = bot.map_err(Refusal::from)?;
    let (Some(server), Some(bot)) = (&*server, &*bot) else {
        return Ok(());
    };
    let channel = server.channel(&channel_id);
    let channel = channel.filter(|one| matches!(one.kind, kind::TEXT | kind::ANNOUNCEMENT));
    let Some(channel) = channel else {
        return Ok(());
    };

    let received = Received {
        engine,
        guild_id,
        channel_id: &channel_id,
        message_id,
        message,
        server,
        bot,
    };
    let content = clean_content::of(message, server).await;
    let facts = facts::of(message, guild_id, &channel.name, content);
    if let Some(config) = tried.iter().find(|config| config.accepts(&facts)) {
        return opening::open(&received, config, &facts).await;
    }
    // A bot doesn't read what it is told, and may answer it.
    if !is_automated
        && let Some(config) = here.iter().find(|one| one.chosen().reject_action != "keep")
    {
        rejection::apply(&received, config).await;
    }
    Ok(())
}

/// The server, read again when it doesn't know the channel: it may have been created since.
pub(crate) async fn server_with(
    guild_id: &str,
    channel_id: &str,
) -> Result<Arc<Option<Server>>, DiscordError> {
    let server = server::server(guild_id).await?;
    let known = (*server).as_ref();
    if known.is_some_and(|server| server.channel(channel_id).is_some()) {
        return Ok(server);
    }
    server::read_again(guild_id).await
}

fn has_flag(message: &MessageCreate, flag: MessageFlags) -> bool {
    message.flags.is_some_and(|flags| flags.contains(flag))
}
