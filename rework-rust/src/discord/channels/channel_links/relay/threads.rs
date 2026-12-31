//! The threads: one opened in a channel is opened in the others, and what is written in one
//! goes to the others.
use runique::{aliases::ADb, prelude::*, sea_orm::Condition, tokio::sync::OwnedMutexGuard};
use twilight_model::{
    channel::{ChannelType, Message},
    gateway::event::Event,
};

use super::{
    bridges_of,
    carried::Carried,
    destinations::Destination,
    original::{Original, name_of},
    sending::{self, reason},
};
use base_discord::{
    DiscordError,
    requests::messages,
    server_content::{
        server::bot_id,
        threads::{NewThread, ThreadState, open, set_state},
    },
};
use base_locks::turns::wait_for_turn;
use discord_shared::{checks::failures::Failed, module::Heard};
use entities_channels::channel_link_group_thread as thread;
use guild_channels::bridges::channel_links::kept_bridges::{KeptBridge, KeptEnd};

/// A thread opened by a member.
struct Opened<'a> {
    id: &'a str,
    name: &'a str,
    guild_id: &'a str,
    /// The channel it is in.
    channel_id: &'a str,
    minutes_before_archive: u32,
}

/// Held while a thread is opened for a bridge in the channel, until it is known as a copy.
async fn openings_in(channel_id: &str) -> OwnedMutexGuard<()> {
    wait_for_turn(format!("bridged-threads-in:{channel_id}")).await
}

/// Held while the copies of a thread are opened: its first message waits for them.
async fn turn_of(thread_id: &str) -> OwnedMutexGuard<()> {
    wait_for_turn(format!("bridged-thread:{thread_id}")).await
}

pub async fn on_opened(heard: &Heard) -> Result<(), Failed> {
    let (Event::ThreadCreate(created), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    let seen = &created.0;
    // The others would read what a few members say between them.
    if seen.kind == ChannelType::PrivateThread {
        return Ok(());
    }
    let Some(channel_id) = seen.parent_id else {
        return Ok(());
    };
    let (id, channel_id) = (seen.id.to_string(), channel_id.to_string());
    let _turn = turn_of(&id).await;
    let engine = &heard.engine;
    let relays = |bridge: &KeptBridge| bridge.relays_threads;
    let bridges = bridges_of(engine, (guild_id, &channel_id), relays).await?;
    if bridges.is_empty() {
        return Ok(());
    }
    // Discord tells the bot of its own threads too.
    let owner = seen.owner_id.map(|owner| owner.to_string());
    if owner == Some(bot_id().await?) {
        drop(openings_in(&channel_id).await);
    }
    let lasts = seen.thread_metadata.as_ref();
    let lasts = lasts.map_or(1440, |state| state.auto_archive_duration.number());
    let opened = Opened {
        id: &id,
        name: seen.name.as_deref().unwrap_or_default(),
        guild_id,
        channel_id: &channel_id,
        minutes_before_archive: u32::from(lasts),
    };
    // The message it was opened on has its identifier.
    let mut first = None;
    for bridge in &bridges {
        let known = search!(thread::Entity => GroupId eq bridge.id.as_str())
            .filter(is_known(&id))
            .all(&engine.db)
            .await?;
        if known.iter().any(|copy| copy.relayed_thread_id == id) {
            continue;
        }
        for end in bridge.from_channel(&channel_id) {
            if known
                .iter()
                .any(|copy| copy.relayed_channel_id == end.channel_id)
            {
                continue;
            }
            if first.is_none() {
                let read = messages::read(&channel_id, &id).await;
                let read = read.unwrap_or_else(|error| {
                    tracing::warn!(%error, id, "premier message d'un fil illisible");
                    None
                });
                first = Some(match read {
                    Some(message) => Some(Original::read(message, guild_id).await),
                    None => None,
                });
            }
            let first = first.as_ref().and_then(Option::as_ref);
            if let Err(why) = open_copy(engine, bridge, end, &opened, first).await {
                tracing::error!(%why, id, vers = end.channel_id, "fil non relayé");
            }
        }
    }
    Ok(())
}

fn is_known(thread_id: &str) -> Condition {
    Condition::any()
        .add(thread::Column::SourceThreadId.eq(thread_id))
        .add(thread::Column::RelayedThreadId.eq(thread_id))
}

async fn open_copy(
    engine: &AEngine,
    bridge: &KeptBridge,
    end: &KeptEnd,
    opened: &Opened<'_>,
    first: Option<&Original>,
) -> Result<(), Failed> {
    let Some(mut to) = Destination::of(engine, end, None).await else {
        return Ok(());
    };
    let channel = to
        .server()
        .and_then(|server| server.channel(&to.channel_id));
    let Some(kind) = channel.map(|channel| channel.kind) else {
        return Ok(());
    };
    let asked = NewThread {
        name: opened.name,
        minutes_before_archive: Some(opened.minutes_before_archive),
        ..NewThread::default()
    };
    let server_name = name_of(opened.guild_id).await;
    let why = reason(to.lang, "y6_clink_thread_reason", &server_name);
    let turn = openings_in(&to.channel_id).await;
    let copy_id = open(&to.channel_id, kind, &asked, &why).await?;
    let copy = thread::ActiveModel {
        group_id: Set(bridge.id.clone()),
        source_thread_id: Set(opened.id.to_string()),
        source_guild_id: Set(opened.guild_id.to_string()),
        source_channel_id: Set(opened.channel_id.to_string()),
        relayed_thread_id: Set(copy_id.clone()),
        relayed_guild_id: Set(to.guild_id.clone()),
        relayed_channel_id: Set(to.channel_id.clone()),
        ..Default::default()
    };
    copy.insert(&engine.db).await?;
    drop(turn);
    if let Some(first) = first {
        let carried = Carried::new(first, bridge);
        if !carried.is_empty() {
            to.thread_id = Some(copy_id);
            sending::send(first, &carried, None, &to).await?;
        }
    }
    Ok(())
}

/// The thread and its copies, by the channel they are in, whichever of them it is.
async fn everywhere(
    db: &ADb,
    bridge_id: &str,
    thread_id: &str,
) -> Result<HashMap<String, String>, DbErr> {
    let known = search!(thread::Entity => GroupId eq bridge_id)
        .filter(is_known(thread_id))
        .first(db)
        .await?;
    let Some(known) = known else {
        return Ok(HashMap::new());
    };
    let source_id = known.source_thread_id;
    let copies = search!(thread::Entity =>
        GroupId eq bridge_id, SourceThreadId eq source_id.as_str())
    .all(db)
    .await?;
    let mut everywhere: HashMap<_, _> = copies
        .into_iter()
        .map(|copy| (copy.relayed_channel_id, copy.relayed_thread_id))
        .collect();
    everywhere.insert(known.source_channel_id, source_id);
    Ok(everywhere)
}

/// A message written in a thread of `channel_id`.
pub async fn on_message(
    engine: &AEngine,
    guild_id: &str,
    channel_id: &str,
    message: &Message,
) -> Result<(), Failed> {
    let relays = |bridge: &KeptBridge| bridge.relays_threads;
    let bridges = bridges_of(engine, (guild_id, channel_id), relays).await?;
    if bridges.is_empty() {
        return Ok(());
    }
    let thread_id = message.channel_id.to_string();
    drop(turn_of(&thread_id).await);
    let original = Original::seen(message, guild_id).await;
    for bridge in &bridges {
        let carried = Carried::new(&original, bridge);
        if carried.is_empty() {
            continue;
        }
        let threads = everywhere(&engine.db, &bridge.id, &thread_id).await?;
        for end in bridge.from_channel(channel_id) {
            let Some(copy_id) = threads.get(&end.channel_id) else {
                continue;
            };
            let Some(to) = Destination::of(engine, end, Some(copy_id)).await else {
                continue;
            };
            if let Err(refusal) = sending::send(&original, &carried, None, &to).await {
                let why = refusal.in_full();
                tracing::error!(
                    why,
                    thread_id,
                    vers = copy_id,
                    "message d'un fil non relayé"
                );
            }
        }
    }
    Ok(())
}

/// The copies of a thread removed are kept, closed.
pub async fn on_deleted(heard: &Heard) -> Result<(), Failed> {
    let (Event::ThreadDelete(deleted), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    let engine = &heard.engine;
    let (id, channel_id) = (deleted.id.to_string(), deleted.parent_id.to_string());
    let relays = |bridge: &KeptBridge| bridge.relays_threads;
    for bridge in bridges_of(engine, (guild_id, &channel_id), relays).await? {
        let known = search!(thread::Entity => GroupId eq bridge.id.as_str())
            .filter(is_known(&id))
            .all(&engine.db)
            .await?;
        if known.is_empty() {
            continue;
        }
        let closed = ThreadState {
            is_archived: Some(true),
            ..ThreadState::default()
        };
        for copy in known.iter().filter(|copy| copy.source_thread_id == id) {
            match set_state(&copy.relayed_thread_id, closed, "").await {
                Ok(()) | Err(DiscordError::Refused(404)) => {}
                Err(error) => {
                    let copy_id = &copy.relayed_thread_id;
                    tracing::warn!(%error, copy_id, "copie d'un fil non archivée");
                }
            }
        }
        thread::Entity::delete_many()
            .filter(thread::Column::GroupId.eq(&bridge.id))
            .filter(is_known(&id))
            .exec(&engine.db)
            .await?;
    }
    Ok(())
}
