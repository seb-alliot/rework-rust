//! `/modrecap`: what the moderation did over the last period, for who asks alone.
// Bot: modrecap.ts.
use base_discord::requests::messages::Message;
use discord_shared::{checks::failures::Failed, sending::calls::CommandCall};
use guild_raid_protection::recap;

pub async fn show(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let recap = recap::of_server(&call.engine.db, guild_id, call.lang).await?;
    call.edit_answer(&Message::embed(recap)).await
}
