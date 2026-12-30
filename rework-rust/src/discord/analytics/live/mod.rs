//! What happens on the servers right now (`analyticsLiveTracker.ts`,
//! `analyticsLiveService.ts`): their last thirty minutes, in memory only. The page of the
//! statistics shows them, and so does the alert on the rhythm of a channel.
pub mod snapshot;
mod window;

use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::{chrono::TimeDelta, prelude::*};
use twilight_model::{channel::message::MessageType, gateway::event::Event};

use self::window::{MINUTES, Summary, Window};
use crate::{ANALYTICS, consent};
use base_database::db::now;
use discord_shared::{failures::Failed, module::Heard, owner, places};

/// The windows of the servers, by their number.
struct Memory {
    windows: HashMap<u64, Window>,
    /// Which time this bot has the module: what it saw the time before has a hole.
    turn: u32,
    since: NaiveDateTime,
    tidied_in: i64,
}

impl Memory {
    fn starting(turn: u32) -> Self {
        let since = now();
        Self {
            windows: HashMap::new(),
            turn,
            since,
            tidied_in: minute_of(since),
        }
    }
}

static MEMORY: LazyLock<Mutex<Memory>> =
    LazyLock::new(|| Mutex::new(Memory::starting(owner::times_taken(ANALYTICS))));

fn memory() -> MutexGuard<'static, Memory> {
    let mut memory = MEMORY.lock().unwrap_or_else(PoisonError::into_inner);
    let turn = owner::times_taken(ANALYTICS);
    if memory.turn != turn {
        *memory = Memory::starting(turn);
    }
    memory
}

/// The minutes since 1970.
fn minute_of(time: NaiveDateTime) -> i64 {
    time.and_utc().timestamp().div_euclid(60)
}

/// Lets `add` count something in the window of the server.
fn count(guild: u64, add: impl FnOnce(&mut Window)) {
    let this_minute = minute_of(now());
    let mut memory = memory();
    if memory.tidied_in != this_minute {
        memory.tidied_in = this_minute;
        memory
            .windows
            .retain(|_, window| !window.forget_before(this_minute));
    }
    add(memory.windows.entry(guild).or_default());
}

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let Some(guild) = message.guild_id else {
        return Ok(());
    };
    // The others tell of something Discord did: a pin, an arrival.
    let is_written = matches!(
        message.kind,
        MessageType::Regular
            | MessageType::Reply
            | MessageType::ChatInputCommand
            | MessageType::ContextMenuCommand
    );
    if message.author.bot
        || message.webhook_id.is_some()
        || !is_written
        || !consent::is_given(&heard.engine, guild_id).await
    {
        return Ok(());
    }
    let written_at = DateTime::from_timestamp(message.timestamp.as_secs(), 0);
    let minute = minute_of(written_at.map_or_else(now, |at| at.naive_utc()));
    let channel = places::counted_in(message.channel_id.get(), message.channel_type).await;
    let author = message.author.id.get();
    count(guild.get(), |window| {
        window.add_message(minute, channel, author);
    });
    Ok(())
}

pub async fn on_member_moved(heard: &Heard) -> Result<(), Failed> {
    let (guild, is_bot, has_joined) = match &heard.event {
        Event::MemberAdd(add) => (add.guild_id, add.user.bot, true),
        Event::MemberRemove(left) => (left.guild_id, left.user.bot, false),
        _ => return Ok(()),
    };
    if is_bot || !consent::is_given(&heard.engine, &guild.to_string()).await {
        return Ok(());
    }
    let minute = minute_of(now());
    count(guild.get(), |window| {
        if has_joined {
            window.add_arrival(minute);
        } else {
            window.add_departure(minute);
        }
    });
    Ok(())
}

/// What the window of the server holds, and since when this bot looks.
fn summary_of(guild: u64, at: NaiveDateTime) -> (Summary, NaiveDateTime) {
    let memory = memory();
    let none = Window::default();
    let window = memory.windows.get(&guild).unwrap_or(&none);
    (window.summary(minute_of(at)), memory.since)
}

/// The messages of the channel over the window. `None` until this bot has looked for as
/// long: any channel would seem silent.
pub fn messages_in(guild: u64, channel: u64) -> Option<u32> {
    let now = now();
    let memory = memory();
    if now - memory.since < TimeDelta::minutes(MINUTES) {
        return None;
    }
    let window = memory.windows.get(&guild);
    Some(window.map_or(0, |window| window.messages_in(channel, minute_of(now))))
}
