//! The reactions: for who reacts, for the message, and for who wrote it. One taken off is
//! only taken from the last two.
use runique::prelude::Utc;
use twilight_model::gateway::{GatewayReaction, event::Event};

use super::authors::{self, Author};
use crate::{
    consent,
    members::{bots, known},
    waiting::{Moment, Waiting, count},
};
use discord_shared::{checks::failures::Failed, module::Heard};

pub async fn on_reaction(heard: &Heard) -> Result<(), Failed> {
    let Some(guild_id) = &heard.guild_id else {
        return Ok(());
    };
    match &heard.event {
        Event::ReactionAdd(added) => add(heard, guild_id, added).await,
        Event::ReactionRemove(gone) => take_off(heard, guild_id, gone).await,
        _ => {}
    }
    Ok(())
}

async fn add(heard: &Heard, guild_id: &str, reaction: &GatewayReaction) {
    let now = Utc::now().naive_utc();
    let moment = Moment::at(now);
    let Some(guild) = reaction.guild_id.map(|id| id.get()) else {
        return;
    };
    let member = reaction.user_id.get();
    if let Some(described) = &reaction.member {
        if described.user.bot {
            bots::remember(member);
            return;
        }
        known::meet(guild, member, &described.roles);
    }
    let message = reaction.message_id.get();
    let author = match authors::of(message) {
        Some(author) => author,
        None => {
            let id = reaction.message_author_id.map(|id| id.get());
            let is_bot = match id {
                Some(id) => bots::is_one(&heard.engine, guild_id, id).await,
                // Supposed to be a member.
                None => false,
            };
            Author { id, is_bot }
        }
    };
    authors::remember(message, author);
    if !consent::is_given(&heard.engine, guild_id).await {
        return;
    }
    count(&heard.engine, |waiting| {
        waiting.server_day(guild, moment).reactions += 1;
        waiting.server_hour(guild, moment).reactions += 1;
        waiting.member_day(guild, member, moment).reactions += 1;
        waiting.add_sign_of_life(guild, member, now);
        change_received(waiting, guild, reaction, author, 1, moment);
    });
}

async fn take_off(heard: &Heard, guild_id: &str, reaction: &GatewayReaction) {
    let moment = Moment::now();
    let Some(guild) = reaction.guild_id.map(|id| id.get()) else {
        return;
    };
    // Discord doesn't describe who takes one off.
    let engine = &heard.engine;
    if bots::is_one(engine, guild_id, reaction.user_id.get()).await
        || !consent::is_given(engine, guild_id).await
    {
        return;
    }
    let author = authors::of(reaction.message_id.get()).unwrap_or(Author {
        id: None,
        is_bot: false,
    });
    count(engine, |waiting| {
        change_received(waiting, guild, reaction, author, -1, moment);
    });
}

/// What the message and its author received. Those of bots aren't counted, and a reaction
/// to oneself is only the message's.
fn change_received(
    waiting: &mut Waiting,
    guild: u64,
    reaction: &GatewayReaction,
    author: Author,
    change: i32,
    moment: Moment,
) {
    if author.is_bot {
        return;
    }
    let message = (guild, reaction.channel_id.get(), reaction.message_id.get());
    waiting.add_message_reaction(message, change, moment);
    if let Some(author) = author.id.filter(|id| *id != reaction.user_id.get()) {
        waiting.gain_day(guild, author, moment).reactions_received += change;
    }
}
