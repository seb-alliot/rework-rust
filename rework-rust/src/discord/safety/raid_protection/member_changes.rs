//! What a profile shows, followed on arrival and at each change: the tag of the server, that
//! of a refused one, and what the AutoMod of Discord blocked.
// Bot: events/raidProtection.ts, `GuildMemberUpdate`.
use runique::prelude::*;
use twilight_model::gateway::event::Event;

use crate::{blocked_profiles, other_servers::tags, settings, tag_role};
use base_discord::server_content::server::Member;
use discord_shared::{
    checks::failures::Failed, messages::described::AsDescribed, module::Heard, turns::wait_for_turn,
};
use entities_protection::raid_protection_config::Model;

/// Discord tells of a tag put on or taken off as of any other change of the member.
pub async fn on_change(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MemberUpdate(update)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    if update.user.bot {
        return Ok(());
    }
    let engine = &heard.engine;
    let Some(settings) = settings::read(&engine.db, guild_id).await? else {
        return Ok(());
    };
    let Some(member) = update.as_described() else {
        return Err(Failed::Undelivered("membre modifié illisible"));
    };
    follow(engine, &settings, &member).await
}

/// Gives or takes the role of the tag, then begins or ends the quarantines.
pub async fn follow(engine: &AEngine, settings: &Model, member: &Member) -> Result<(), Failed> {
    let (guild_id, user_id) = (settings.guild_id.as_str(), member.id());
    if let Err(failure) = tag_role::follow(&engine.db, settings, member).await {
        tracing::error!(%failure, guild_id, user_id, "rôle de tag non synchronisé");
    }
    // Going into quarantine changes the member too: that change waits for the quarantine to
    // be written, or it would begin a second one and lose the roles to give back.
    let _turn = wait_for_turn(format!("quarantine:{guild_id}:{user_id}")).await;
    tags::follow(engine, guild_id, member, settings).await?;
    blocked_profiles::follow(&engine.db, settings, member).await
}
