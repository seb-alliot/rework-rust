//! What the members do on Discord, counted for the quests of their server
//! (`quests.module.ts`). The game counts what is done in it by itself.
mod days;
pub mod relayed;
mod stays;
mod wanted;

use runique::prelude::*;
use twilight_model::{channel::message::MessageFlags, gateway::event::Event};

use base_discord::server_content::server;
use discord_shared::{checks::failures::Failed, messages::places, module::Heard};
use guild_progression::quests::{self, Action, Objective};
use wanted::Wanted;

/// A member who does something the quests may ask for.
struct Doer<'a> {
    engine: &'a AEngine,
    guild_id: &'a str,
    user_id: &'a str,
}

impl Doer<'_> {
    /// Counts what they did, in `channel` when it was in one. Nothing is looked for when no
    /// quest asks for it.
    async fn did(
        &self,
        objective: Objective,
        amount: i64,
        channel: Option<u64>,
    ) -> Result<(), DbErr> {
        let wanted = Wanted::of(self.engine, self.guild_id).await?;
        if !wanted.has(&objective) {
            return Ok(());
        }
        let action = match channel {
            Some(channel) => {
                self.action_in(channel, wanted.asks_category(&objective))
                    .await
            }
            None => Action::default(),
        };
        self.track(objective, amount, action).await;
        Ok(())
    }

    async fn track(&self, objective: Objective, amount: i64, action: Action) {
        let (engine, guild_id, user_id) = (self.engine, self.guild_id, self.user_id);
        quests::track(engine, guild_id, user_id, objective, amount, action).await;
    }

    /// A thread counts for the channel it was opened in, and for its category: this one is
    /// only read when a quest asks for it.
    async fn action_in(&self, channel: u64, asks_category: bool) -> Action {
        let channel_id = places::counted_in(channel, None).await.to_string();
        let category_id = if asks_category {
            self.category_of(&channel_id).await
        } else {
            None
        };
        Action {
            channel_id: Some(channel_id),
            category_id,
            ..Action::default()
        }
    }

    async fn category_of(&self, channel_id: &str) -> Option<String> {
        let guild_id = self.guild_id;
        match server::server(guild_id).await {
            Ok(server) => {
                let channel = (*server).as_ref()?.channel(channel_id)?;
                channel.parent_id().map(str::to_string)
            }
            Err(error) => {
                tracing::warn!(%error, guild_id, channel_id, "catégorie du salon inconnue");
                None
            }
        }
    }
}

/// The most frequent of all: a server without such a quest only costs a look in Redis.
pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let is_for_one = message
        .flags
        .is_some_and(|flags| flags.contains(MessageFlags::EPHEMERAL));
    if message.author.bot
        || message.content.starts_with('/')
        || message.interaction_metadata.is_some()
        || is_for_one
    {
        return Ok(());
    }
    let user_id = message.author.id.to_string();
    let doer = Doer {
        engine: &heard.engine,
        guild_id,
        user_id: &user_id,
    };
    let wanted = Wanted::of(doer.engine, guild_id).await?;
    let done = [
        (Objective::SendMessages, true),
        (Objective::ReplyMessages, message.reference.is_some()),
    ];
    let done = done
        .into_iter()
        .filter(|(objective, is_done)| *is_done && wanted.has(objective));
    let done: Vec<Objective> = done.map(|(objective, _)| objective).collect();
    if !done.is_empty() {
        let asks_category = done.iter().any(|one| wanted.asks_category(one));
        let action = Action {
            content: Some(message.content.clone()),
            attachments: message.attachments.len(),
            mentions: mentions_in(&message.content),
            ..doer
                .action_in(message.channel_id.get(), asks_category)
                .await
        };
        for objective in done {
            doer.track(objective, 1, action.clone()).await;
        }
    }
    let written_at = DateTime::from_timestamp(message.timestamp.as_secs(), 0);
    let today = written_at.unwrap_or_else(Utc::now).date_naive();
    days::count(&doer, &wanted, today).await?;
    Ok(())
}

/// How many members or roles the text names: `<@1>`, `<@!1>` or `<@&1>`.
fn mentions_in(content: &str) -> usize {
    let named = content.split("<@").skip(1).filter(|rest| {
        let rest = rest.strip_prefix(['!', '&']).unwrap_or(rest);
        rest.split_once('>')
            .is_some_and(|(id, _)| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()))
    });
    named.count()
}

pub async fn on_reaction(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::ReactionAdd(added)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    if added.member.as_ref().is_some_and(|member| member.user.bot) {
        return Ok(());
    }
    let doer = Doer {
        engine: &heard.engine,
        guild_id,
        user_id: &added.user_id.to_string(),
    };
    let channel = added.channel_id.get();
    Ok(doer.did(Objective::ReactMessages, 1, Some(channel)).await?)
}

pub async fn on_thread(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::ThreadCreate(thread)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    // Also told of when the bot is added to a thread that was there already.
    let (Some(true), Some(owner_id)) = (thread.newly_created, thread.owner_id) else {
        return Ok(());
    };
    let doer = Doer {
        engine: &heard.engine,
        guild_id,
        user_id: &owner_id.to_string(),
    };
    let channel = thread.parent_id.unwrap_or(thread.id).get();
    Ok(doer.did(Objective::CreateThreads, 1, Some(channel)).await?)
}

pub async fn on_voice(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::VoiceStateUpdate(state)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    if state.member.as_ref().is_some_and(|member| member.user.bot) {
        return Ok(());
    }
    let Some(stay) = stays::ended(state, heard.voice_before.as_deref()) else {
        return Ok(());
    };
    let doer = Doer {
        engine: &heard.engine,
        guild_id,
        user_id: &state.user_id.to_string(),
    };
    Ok(doer
        .did(Objective::VoiceMinutes, stay.minutes, Some(stay.channel))
        .await?)
}
