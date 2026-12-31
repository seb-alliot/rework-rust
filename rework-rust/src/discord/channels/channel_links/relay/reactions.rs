//! A reaction goes to the message and to all its copies, wherever it was put.
use runique::prelude::*;
use twilight_model::{channel::message::EmojiReactionType, gateway::event::Event};

use super::{
    bridges_of,
    copies::{self, Place},
};
use base_discord::requests::messages::react;
use discord_shared::{checks::failures::Failed, module::Heard};
use guild_channels::bridges::channel_links::kept_bridges::KeptBridge;

pub async fn on_reaction(heard: &Heard) -> Result<(), Failed> {
    let (Event::ReactionAdd(added), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    let reaction = &added.0;
    if (reaction.member.as_ref()).is_some_and(|member| member.user.bot) {
        return Ok(());
    }
    let emoji = match &reaction.emoji {
        EmojiReactionType::Custom {
            id,
            name: Some(name),
            ..
        } => format!("{name}:{id}"),
        // Removed from its server meanwhile.
        EmojiReactionType::Custom { .. } => return Ok(()),
        EmojiReactionType::Unicode { name } => name.clone(),
    };
    let engine = &heard.engine;
    let (channel_id, message_id) = (
        reaction.channel_id.to_string(),
        reaction.message_id.to_string(),
    );
    let relays = |bridge: &KeptBridge| bridge.relays_reactions;
    for bridge in bridges_of(engine, (guild_id, &channel_id), relays).await? {
        let ends = bridge.from_channel(&channel_id);
        if ends.is_empty() {
            continue;
        }
        let place = Place {
            channel_id: &channel_id,
            message_id: &message_id,
        };
        let everywhere = copies::everywhere(&engine.db, &bridge.id, place).await?;
        for end in ends {
            let Some(copy_id) = everywhere.get(&end.channel_id) else {
                continue;
            };
            if let Err(refusal) = react(&end.channel_id, copy_id, &emoji).await {
                let why = refusal.in_full();
                tracing::debug!(why, vers = end.channel_id, "réaction non relayée");
            }
        }
    }
    Ok(())
}
