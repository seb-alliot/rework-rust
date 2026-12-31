//! The messages pinned in a channel are in the others too. Discord only tells that the
//! list of a channel changed: both sides are compared, on the messages whose copies are
//! known alone. What this pins is told in turn, and finds the channels in agreement.
use runique::{prelude::*, sea_orm::Condition};
use twilight_model::gateway::event::Event;

use super::{bridges_of, destinations::Destination, original::name_of, sending::reason};
use base_discord::requests::messages::{pin, pinned, unpin};
use discord_shared::{checks::failures::Failed, module::Heard};
use entities_channels::channel_link_group_message as copy;
use guild_channels::bridges::channel_links::kept_bridges::KeptBridge;

/// What is read of the list of a channel: past it, a message that isn't there may be pinned.
const MOST_READ: usize = 50;

struct Pinned {
    ids: HashSet<String>,
    is_whole: bool,
}

/// `None` when Discord doesn't tell: taken for an empty list, it would unpin everything.
async fn pinned_in(channel_id: &str) -> Option<Pinned> {
    let read = pinned(channel_id).await;
    let read = read
        .inspect_err(|error| tracing::warn!(%error, channel_id, "épingles illisibles"))
        .ok()?;
    Some(Pinned {
        is_whole: read.len() < MOST_READ,
        ids: read.into_iter().map(|message| message.id).collect(),
    })
}

/// The messages of the bridge among `ids`, each with its copies by channel.
async fn known_among(
    db: &ADb,
    bridge_id: &str,
    ids: &[&str],
) -> Result<Vec<HashMap<String, String>>, DbErr> {
    let rows = search!(copy::Entity => GroupId eq bridge_id)
        .filter(
            Condition::any()
                .add(copy::Column::SourceMessageId.is_in(ids.iter().copied()))
                .add(copy::Column::RelayedMessageId.is_in(ids.iter().copied())),
        )
        .all(db)
        .await?;
    let mut messages: HashMap<String, HashMap<String, String>> = HashMap::new();
    for row in rows {
        let source_id = row.source_message_id;
        let everywhere = messages.entry(source_id.clone()).or_default();
        everywhere.insert(row.source_channel_id, source_id);
        everywhere.insert(row.relayed_channel_id, row.relayed_message_id);
    }
    Ok(messages.into_values().collect())
}

pub async fn on_pins_changed(heard: &Heard) -> Result<(), Failed> {
    let (Event::ChannelPinsUpdate(changed), Some(guild_id)) = (&heard.event, &heard.guild_id)
    else {
        return Ok(());
    };
    let engine = &heard.engine;
    let channel_id = changed.channel_id.to_string();
    let relays = |bridge: &KeptBridge| bridge.relays_pins;
    let mut bridges = bridges_of(engine, (guild_id, &channel_id), relays).await?;
    bridges.retain(|bridge| !bridge.from_channel(&channel_id).is_empty());
    if bridges.is_empty() {
        return Ok(());
    }
    let Some(here) = pinned_in(&channel_id).await else {
        return Ok(());
    };
    let server_name = name_of(guild_id).await;
    for bridge in &bridges {
        for end in bridge.from_channel(&channel_id) {
            let Some(to) = Destination::of(engine, end, None).await else {
                continue;
            };
            let Some(there) = pinned_in(&to.channel_id).await else {
                continue;
            };
            let ids: Vec<&str> = here.ids.union(&there.ids).map(String::as_str).collect();
            if ids.is_empty() {
                continue;
            }
            let why = reason(to.lang, "y6_clink_pin_reason", &server_name);
            for everywhere in known_among(&engine.db, &bridge.id, &ids).await? {
                let own = everywhere.get(&channel_id);
                let (Some(own), Some(copy_id)) = (own, everywhere.get(&to.channel_id)) else {
                    continue;
                };
                let is_pinned = here.ids.contains(own);
                if is_pinned == there.ids.contains(copy_id) {
                    continue;
                }
                let done = if is_pinned {
                    pin(&to.channel_id, copy_id, &why).await
                } else if here.is_whole {
                    unpin(&to.channel_id, copy_id, &why).await
                } else {
                    continue;
                };
                if let Err(error) = done {
                    tracing::warn!(%error, vers = to.channel_id, "épingle non relayée");
                }
            }
        }
    }
    Ok(())
}
