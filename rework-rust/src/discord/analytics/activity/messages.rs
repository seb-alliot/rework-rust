//! The messages of the members, and those that answer another.
use twilight_model::{channel::message::MessageType, gateway::event::Event};

use super::authors::{self, Author};
use crate::{
    consent,
    members::{bots, known},
    waiting::{Moment, count},
};
use discord_shared::{checks::failures::Failed, module::Heard};

/// The most frequent of all: nothing is asked of anyone, but twice a server every ten
/// seconds.
pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let Some(guild) = message.guild_id.map(|id| id.get()) else {
        return Ok(());
    };
    let moment = Moment::now();
    let author = message.author.id.get();
    // So are the webhooks.
    if message.author.bot {
        if message.webhook_id.is_none() {
            bots::remember(author);
        }
        let written_by = Author {
            id: Some(author),
            is_bot: true,
        };
        authors::remember(message.id.get(), written_by);
        return Ok(());
    }
    if let Some(member) = &message.member {
        known::meet(guild, author, &member.roles);
    }
    if !consent::is_given(&heard.engine, guild_id).await {
        return Ok(());
    }
    let is_reply = message.kind == MessageType::Reply;
    count(&heard.engine, |waiting| {
        waiting.server_day(guild, moment).messages += 1;
        waiting.server_hour(guild, moment).messages += 1;
        waiting.add_message(guild, message.channel_id.get(), author, moment);
        let day = waiting.member_day(guild, author, moment);
        day.messages += 1;
        day.replies += i32::from(is_reply);
        waiting.member_hour(guild, author, moment).messages += 1;
    });
    Ok(())
}
