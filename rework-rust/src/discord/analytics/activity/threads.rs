//! The threads the members open.
use twilight_model::gateway::event::Event;

use crate::{
    consent,
    waiting::{Moment, count},
};
use discord_shared::{checks::failures::Failed, module::Heard};

pub async fn on_thread(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::ThreadCreate(thread)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    // Also told of when the bot is added to a thread that was there already.
    if thread.newly_created != Some(true) {
        return Ok(());
    }
    let (Some(guild), Some(owner)) = (thread.guild_id, thread.owner_id) else {
        return Ok(());
    };
    let moment = Moment::now();
    if consent::is_given(&heard.engine, guild_id).await {
        count(&heard.engine, |waiting| {
            waiting.server_hour(guild.get(), moment).threads += 1;
            let day = waiting.member_day(guild.get(), owner.get(), moment);
            day.threads += 1;
        });
    }
    Ok(())
}
