//! What the members say to each other (`conversationTracker.ts`): how long a member waits
//! for an answer in each channel, who answers and mentions whom, and what follows a mass
//! mention. Never what was written. A thread is a conversation of its own, counted for its
//! channel.
pub mod mass_pings;
mod memory;
pub mod turns;

use runique::prelude::*;
use twilight_model::{
    channel::message::MessageReferenceType,
    gateway::{
        event::Event,
        payload::incoming::{GuildCreate, MessageCreate},
    },
};

pub use self::memory::keep_for_next_start;
use self::{
    mass_pings::{Kind, Ping, sent_at},
    memory::change,
    turns::Turn,
};
use crate::{
    consent,
    content::is_written,
    waiting::{Moment, Waiting, count},
};
use discord_shared::{checks::failures::Failed, messages::places, module::Heard};

/// Heard even where nothing is counted: an hour with messages left out can't be compared
/// with another.
pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let Some(guild) = message.guild_id.map(|id| id.get()) else {
        return Ok(());
    };
    let is_human = !message.author.bot && message.webhook_id.is_none();
    // Those of the bots count too: their announcements are followed.
    let mentions_many = message.mention_everyone || !message.mention_roles.is_empty();
    if !is_written(message.kind) || !(is_human || mentions_many) {
        return Ok(());
    }
    let engine = &heard.engine;
    let (id, own_channel) = (message.id.get(), message.channel_id.get());
    let author = message.author.id.get();
    if !consent::is_counted(engine, guild_id).await {
        if is_human {
            change(engine, |memory| {
                memory.turns.forget_in(own_channel);
                memory.pings.miss(guild, sent_at(id));
            })
            .await;
        }
        return Ok(());
    }

    let channel = places::counted_in(own_channel, message.channel_type).await;
    let ended = change(engine, |memory| {
        if is_human {
            memory.pings.add_message(guild, id, author);
        }
        if mentions_many {
            let ping = Ping {
                id,
                channel,
                author,
                kind: kind_of(message),
            };
            memory.add_ping(guild, ping);
        }
        let turn = Turn {
            guild,
            channel,
            author,
            at: sent_at(id),
        };
        is_human.then(|| memory.turns.speak(own_channel, turn))
    })
    .await;
    if let Some(ended) = ended {
        count(engine, |waiting| {
            if let Some(ended) = ended {
                waiting.add_turn(ended);
            }
            add_exchanges(waiting, guild, message);
        });
    }
    Ok(())
}

fn kind_of(message: &MessageCreate) -> Kind {
    if !message.mention_everyone {
        Kind::Role
    } else if message.content.contains("@everyone") {
        // Discord doesn't tell the two apart.
        Kind::Everyone
    } else {
        Kind::Here
    }
}

/// Whom the member answers, and whom they mention.
fn add_exchanges(waiting: &mut Waiting, guild: u64, message: &MessageCreate) {
    let moment = Moment::of(message.timestamp);
    let author = message.author.id;
    let is_reply = message
        .reference
        .as_ref()
        .is_some_and(|reference| reference.kind == MessageReferenceType::Default);
    let answered = message.referenced_message.as_ref();
    let answered = answered
        .filter(|_| is_reply)
        .map(|answered| &answered.author);
    if let Some(answered) = answered.filter(|answered| !answered.bot && answered.id != author) {
        waiting
            .exchange_day(guild, (author.get(), answered.id.get()), moment)
            .replies += 1;
    }
    let answered = answered.map(|answered| answered.id);
    for mentioned in &message.mentions {
        // Discord mentions who is answered by itself: this was counted as an answer.
        if mentioned.bot || mentioned.id == author || Some(mentioned.id) == answered {
            continue;
        }
        waiting
            .exchange_day(guild, (author.get(), mentioned.id.get()), moment)
            .mentions += 1;
    }
}

/// Some leave because of a mass mention.
pub async fn on_departure(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MemberRemove(left)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    if left.user.bot {
        return Ok(());
    }
    let (guild, now) = (left.guild_id.get(), Utc::now().timestamp_millis());
    let is_counted = consent::is_counted(&heard.engine, guild_id).await;
    change(&heard.engine, |memory| {
        if is_counted {
            memory.pings.add_departure(guild, now);
        } else {
            memory.pings.miss(guild, now);
        }
    })
    .await;
    Ok(())
}

/// A server that just came, or a channel or a server that is gone.
pub async fn on_change(heard: &Heard) {
    let engine = &heard.engine;
    match &heard.event {
        Event::GuildCreate(found) => {
            if let GuildCreate::Available(server) = &**found
                && let Some(joined_at) = server.joined_at
            {
                let (guild, joined_at) = (server.id.get(), joined_at.as_secs() * 1000);
                change(engine, |memory| memory.pings.follow_from(guild, joined_at)).await;
            }
        }
        Event::ChannelDelete(gone) => {
            let channel = gone.id.get();
            change(engine, |memory| memory.turns.forget_channel(channel)).await;
        }
        // Still a server of the bot when Discord only can't show it for now.
        Event::GuildDelete(left) if left.unavailable != Some(true) => {
            let guild = left.id.get();
            change(engine, |memory| {
                memory.turns.forget_server(guild);
                memory.pings.forget(guild);
            })
            .await;
        }
        _ => {}
    }
}

/// Counts what nobody answered in time, and the mass mentions sent an hour ago.
pub async fn look_back(engine: &AEngine) -> Result<(), Failed> {
    let now = Utc::now().timestamp_millis();
    let (turns, pings) = change(engine, |memory| {
        (memory.turns.end_old(now), memory.pings.finish(now))
    })
    .await;
    let guilds = turns.iter().map(|turn| turn.guild);
    let guilds: HashSet<u64> = guilds.chain(pings.iter().map(|ping| ping.guild)).collect();
    // Some may have changed their mind meanwhile.
    let mut counted = HashSet::new();
    for guild in guilds {
        if consent::is_counted(engine, &guild.to_string()).await {
            counted.insert(guild);
        }
    }
    if counted.is_empty() {
        return Ok(());
    }
    count(engine, |waiting| {
        for turn in turns {
            if counted.contains(&turn.guild) {
                waiting.add_turn(turn);
            }
        }
        for ping in pings {
            if counted.contains(&ping.guild) {
                waiting.add_mass_ping(ping);
            }
        }
    });
    Ok(())
}
