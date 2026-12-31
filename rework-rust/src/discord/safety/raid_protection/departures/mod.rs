//! What follows a departure and a ban: the roles of the member are kept for their return,
//! and what a sanction given in Discord itself leaves behind is cleaned up.
// Bot: events/raidProtection.ts, `GuildMemberRemove` and `GuildBanAdd`.
mod sanctions_in_discord;

use twilight_model::gateway::event::Event;

use crate::{kept_roles, settings};
use discord_shared::{checks::failures::Failed, module::Heard};
use entities_sanctions::sanction::SanctionType;

pub async fn on_departure(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MemberRemove(left)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let engine = &heard.engine;
    let Some(settings) = settings::read(&engine.db, guild_id).await? else {
        return Ok(());
    };
    let user_id = left.user.id.to_string();
    let kept = if left.user.bot {
        Ok(())
    } else {
        kept_roles::keep(engine, &settings, &user_id).await
    };
    sanctions_in_discord::clean_up(engine, &settings, user_id, SanctionType::Kick);
    kept
}

pub async fn on_ban(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::BanAdd(ban)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let engine = &heard.engine;
    if let Some(settings) = settings::read(&engine.db, guild_id).await? {
        let user_id = ban.user.id.to_string();
        sanctions_in_discord::clean_up(engine, &settings, user_id, SanctionType::Ban);
    }
    Ok(())
}
