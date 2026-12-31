//! The words the members write the most, on the servers that asked for them
//! (`wordStatsService.ts`): each is counted by day, without its message nor its author.
mod common_words;
pub mod tokens;

use twilight_model::gateway::event::Event;

use crate::{
    consent,
    waiting::{Moment, count},
};
use discord_shared::{checks::failures::Failed, module::Heard};

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let Some(guild) = message.guild_id.map(|id| id.get()) else {
        return Ok(());
    };
    if message.author.bot
        || message.content.is_empty()
        || !consent::is_given_for_words(&heard.engine, guild_id).await
    {
        return Ok(());
    }
    let words = tokens::words_of(&message.content);
    if words.is_empty() {
        return Ok(());
    }
    let moment = Moment::of(message.timestamp);
    count(&heard.engine, |waiting| {
        for word in words {
            waiting.add_word(guild, word, moment);
        }
    });
    Ok(())
}
