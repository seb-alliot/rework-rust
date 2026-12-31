//! A channel just made is hidden from the members in quarantine.
// Bot: events/raidProtection.ts, `ChannelCreate`.
use twilight_model::gateway::event::Event;

use crate::failed;
use discord_shared::{failures::Failed, module::Heard};
use guild_moderation::applied_sanctions::jail::setup::close_new;

pub async fn on_creation(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::ChannelCreate(made)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let closed = close_new(&heard.engine.db, guild_id, &made.id.to_string()).await;
    closed.map_err(failed)
}
