//! The messages of the channels, their edits and their removals.
use runique::{prelude::*, tokio::sync::OwnedMutexGuard};
use twilight_model::{
    channel::{Message, message::MessageType},
    gateway::event::Event,
};

use super::{
    bridges_of,
    carried::Carried,
    copies::{self, Place},
    destinations::Destination,
    original::{Original, author_of},
    polls,
    sending::{self, Quote},
    threads,
};
use base_locks::turns::wait_for_turn;
use base_writing::sent_values::{cut_text, length};
use discord_analytics::{Relayed, count_relayed};
use discord_shared::{checks::failures::Failed, messages::places, module::Heard};
use entities_channels::channel_link_group_message as copy;
use guild_channels::bridges::channel_links::kept_bridges::{self, KeptBridge};

/// What a quote shows of the message answered.
const QUOTED: usize = 50;

/// What members write themselves: Discord also writes in their name that they joined, or
/// opened a thread.
pub fn is_written(message: &Message) -> bool {
    !message.author.bot && matches!(message.kind, MessageType::Regular | MessageType::Reply)
}

/// Waits until nothing else happens to the copies of the message.
async fn turn_of(message_id: &str) -> OwnedMutexGuard<()> {
    wait_for_turn(format!("bridged-message:{message_id}")).await
}

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Event::MessageCreate(message), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    if !is_written(message) {
        return Ok(());
    }
    let engine = &heard.engine;
    if kept_bridges::of_server(engine, guild_id).await?.is_empty() {
        return Ok(());
    }
    let channel = message.channel_id.get();
    let around = places::counted_in(channel, message.channel_type).await;
    if around != channel {
        return threads::on_message(engine, guild_id, &around.to_string(), message).await;
    }
    let channel_id = channel.to_string();
    let bridges = bridges_of(engine, (guild_id, &channel_id), |_| true).await?;
    if bridges.is_empty() {
        return Ok(());
    }
    let _turn = turn_of(&message.id.to_string()).await;
    let original = Original::seen(message, guild_id).await;
    for bridge in &bridges {
        relay(engine, bridge, (guild_id, &channel_id), message, &original).await?;
        if let Some(poll) = message.poll.as_ref().filter(|_| bridge.relays_polls) {
            polls::relay(engine, bridge, message, poll, &original).await;
        }
    }
    Ok(())
}

/// The message answered, by channel; none for one forwarded, whose reference is another
/// thing.
async fn answered(
    engine: &AEngine,
    bridge: &KeptBridge,
    message: &Message,
) -> Result<HashMap<String, String>, DbErr> {
    let reference = message.reference.as_ref();
    let reference = reference.filter(|_| message.message_snapshots.is_empty());
    let Some(answered) = reference.and_then(|reference| reference.message_id) else {
        return Ok(HashMap::new());
    };
    let (channel_id, message_id) = (message.channel_id.to_string(), answered.to_string());
    let place = Place {
        channel_id: &channel_id,
        message_id: &message_id,
    };
    copies::everywhere(&engine.db, &bridge.id, place).await
}

fn quote_in(
    message: &Message,
    answered: &HashMap<String, String>,
    to: &Destination,
) -> Option<Quote> {
    let place = Place {
        channel_id: &to.channel_id,
        message_id: answered.get(&to.channel_id)?,
    };
    let quoted = message.referenced_message.as_deref();
    let text = quoted.map_or("", |quoted| &quoted.content);
    let more = if length(text) > QUOTED { "…" } else { "" };
    let beginning = cut_text(text, QUOTED).replace('\n', " ");
    Some(Quote {
        author: quoted.map_or("?", author_of).to_string(),
        beginning: format!("{beginning}{more}"),
        address: sending::address_of(&to.guild_id, place),
    })
}

async fn relay(
    engine: &AEngine,
    bridge: &KeptBridge,
    (guild_id, channel_id): (&str, &str),
    message: &Message,
    original: &Original,
) -> Result<(), DbErr> {
    let ends = bridge.from_channel(channel_id);
    let carried = Carried::new(original, bridge);
    if ends.is_empty() || carried.is_empty() {
        return Ok(());
    }
    let answered = answered(engine, bridge, message).await?;
    let message_id = message.id.to_string();
    let source = Place {
        channel_id,
        message_id: &message_id,
    };
    let of_bridge = (bridge.id.as_str(), bridge.owner_guild_id.as_str());
    let mut is_sent = false;
    for end in ends {
        let Some(to) = Destination::of(engine, end, None).await else {
            continue;
        };
        let quote = quote_in(message, &answered, &to);
        let sent = sending::send(original, &carried, quote.as_ref(), &to).await;
        let became = match sent {
            Ok(written) => {
                copies::save(&engine.db, bridge, source, &to, written).await;
                is_sent = true;
                Relayed::Received
            }
            Err(refusal) => {
                let why = refusal.in_full();
                tracing::error!(why, message_id, vers = to.channel_id, "message non relayé");
                Relayed::Lost
            }
        };
        let at = (to.guild_id.as_str(), to.channel_id.as_str());
        count_relayed(engine, of_bridge, at, became).await;
    }
    if is_sent {
        let from = (guild_id, channel_id);
        count_relayed(engine, of_bridge, from, Relayed::Sent).await;
    }
    Ok(())
}

pub async fn on_edited(heard: &Heard) -> Result<(), Failed> {
    let (Event::MessageUpdate(updated), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    let message = &updated.0;
    // Discord also tells here of the preview of an address, or of a poll that ends.
    let is_edited = message.edited_timestamp.is_some() && message.poll.is_none();
    if !is_written(message) || !is_edited {
        return Ok(());
    }
    let engine = &heard.engine;
    let (channel_id, message_id) = (message.channel_id.to_string(), message.id.to_string());
    let relays = |bridge: &KeptBridge| bridge.relays_edits && bridge.relays_text;
    let bridges = bridges_of(engine, (guild_id, &channel_id), relays).await?;
    if bridges.is_empty() {
        return Ok(());
    }
    let _turn = turn_of(&message_id).await;
    let source = Place {
        channel_id: &channel_id,
        message_id: &message_id,
    };
    let mut original = None;
    for bridge in &bridges {
        let copies = copies::of_source(&engine.db, &bridge.id, source).await?;
        if copies.is_empty() {
            continue;
        }
        if original.is_none() {
            original = Some(Original::seen(message, guild_id).await);
        }
        let Some(original) = &original else {
            continue;
        };
        let carried = Carried::new(original, bridge);
        let answered = answered(engine, bridge, message).await?;
        for copy in &copies {
            let (guild_id, channel_id) = (&copy.relayed_guild_id, &copy.relayed_channel_id);
            let Some(to) = Destination::at(engine, guild_id, channel_id).await else {
                continue;
            };
            let quote = quote_in(message, &answered, &to);
            let written = sending::rewrite(original, &carried, quote.as_ref(), copy, &to).await;
            if let Err(refusal) = written {
                let why = refusal.in_full();
                tracing::warn!(why, message_id, vers = channel_id, "copie non modifiée");
            }
        }
    }
    Ok(())
}

pub async fn on_deleted(heard: &Heard) -> Result<(), Failed> {
    let (channel_id, message_ids) = match &heard.event {
        Event::MessageDelete(deleted) => (deleted.channel_id, vec![deleted.id.to_string()]),
        Event::MessageDeleteBulk(deleted) => {
            let ids = deleted.ids.iter().map(ToString::to_string);
            (deleted.channel_id, ids.collect())
        }
        _ => return Ok(()),
    };
    let Some(guild_id) = &heard.guild_id else {
        return Ok(());
    };
    let engine = &heard.engine;
    let channel_id = channel_id.to_string();
    let relays = |bridge: &KeptBridge| bridge.relays_deletes;
    let bridges = bridges_of(engine, (guild_id, &channel_id), relays).await?;
    if bridges.is_empty() {
        return Ok(());
    }
    // One being relayed has its copy known at the end of its turn.
    for message_id in &message_ids {
        drop(turn_of(message_id).await);
    }
    for bridge in &bridges {
        let copies = search!(copy::Entity =>
            GroupId eq bridge.id.as_str(),
            SourceChannelId eq channel_id.as_str(),
            SourceMessageId in (message_ids.clone()))
        .all(&engine.db)
        .await?;
        if copies.is_empty() {
            continue;
        }
        for copy in &copies {
            sending::remove(copy).await;
        }
        let ids = copies.into_iter().map(|copy| copy.id);
        copy::Entity::delete_many()
            .filter(copy::Column::Id.is_in(ids))
            .exec(&engine.db)
            .await?;
    }
    Ok(())
}
