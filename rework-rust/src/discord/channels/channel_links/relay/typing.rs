//! While a member writes in a channel, the bot shows as writing in the others.
use runique::prelude::*;
use twilight_model::gateway::event::Event;

use super::bridges_of;
use base_discord::requests::messages::type_in;
use base_memory::short_memory::ShortMemory;
use discord_shared::{checks::failures::Failed, module::Heard};

/// Discord shows it for ten seconds: several who write at once ask it once.
static SHOWN: LazyLock<ShortMemory<()>> =
    LazyLock::new(|| ShortMemory::new(Duration::from_secs(5)));

pub async fn on_typing(heard: &Heard) -> Result<(), Failed> {
    let (Event::TypingStart(typing), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    if (typing.member.as_ref()).is_some_and(|member| member.user.bot) {
        return Ok(());
    }
    let channel_id = typing.channel_id.to_string();
    for bridge in bridges_of(&heard.engine, (guild_id, &channel_id), |_| true).await? {
        for end in bridge.from_channel(&channel_id) {
            if SHOWN.recall(&end.channel_id).is_some() {
                continue;
            }
            SHOWN.keep(&end.channel_id, ());
            if let Err(error) = type_in(&end.channel_id).await {
                tracing::debug!(%error, vers = end.channel_id, "écriture en cours non relayée");
            }
        }
    }
    Ok(())
}
