//! The points of a reaction. They don't come with XP as the others do: what keeps a member
//! or a channel from gaining any is checked here too, else the channels of spam would pay.
use twilight_model::gateway::event::Event;

use discord_leveling::gains::{places, settings::GainSettings};
use discord_shared::{
    checks::failures::Failed, module::Heard, server::server_settings::ServerSettings,
};
use guild_prestige::earned_points;

pub async fn reward(heard: &Heard) -> Result<(), Failed> {
    let (Event::ReactionAdd(reaction), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    let member = reaction.member.as_ref();
    if member.is_some_and(|member| member.user.bot) {
        return Ok(());
    }
    let engine = &heard.engine;
    // Without the levels, nothing feeds the ranking.
    let settings = GainSettings::lately(engine, guild_id).await?;
    let Some(settings) = &*settings else {
        return Ok(());
    };
    let user_id = reaction.user_id.to_string();
    let channel_id = reaction.channel_id.to_string();
    let roles = member.iter().flat_map(|member| &member.roles);
    let role_ids: Vec<String> = roles.map(ToString::to_string).collect();
    if settings.ignores_channel(&channel_id) || settings.ignores_one_of(&role_ids) {
        return Ok(());
    }
    let server = ServerSettings::lately(engine, guild_id).await?;
    let server = (*server).as_ref();
    if places::is_kept_out(server, guild_id, &user_id, &role_ids, &channel_id).await {
        return Ok(());
    }
    Ok(earned_points::credit_reaction(engine, guild_id, &user_id).await?)
}
