//! The name of a member, looked at when they arrive and when something changes about them.
// Bot: events/nicknameModeration.ts.
use runique::prelude::*;
use twilight_model::gateway::event::Event;

use base_database::server_part::ServerPart;
use base_discord::{
    rights::reach::BotReach,
    server_content::server::{self, Member},
};
use discord_shared::{checks::failures::Failed, messages::described::AsDescribed, module::Heard};
use guild_core::language;
use guild_raid_protection::arrivals::admitted;

use crate::{
    replacing::{AT_ONCE, Place},
    rules::{Rules, Settings, is_replacement},
};

pub async fn on_arrival(heard: &Heard) -> Result<(), Failed> {
    let Event::MemberAdd(add) = &heard.event else {
        return Ok(());
    };
    let guild_id = add.guild_id.to_string();
    let settings = Settings::of_server(&heard.engine.db, &guild_id).await?;
    let settings = settings.filter(|settings| settings.nick_mod_on_join);
    let Some(settings) = settings else {
        return Ok(());
    };
    let Some(member) = add.member.as_described::<Member>() else {
        return Err(Failed::Undelivered("membre arrivé illisible"));
    };
    if !admitted(&heard.engine, &guild_id, &member).await {
        return Ok(());
    }
    look_at(heard, &guild_id, &member, settings).await
}

/// Discord doesn't say what the name was before: it is looked at at any change.
pub async fn on_change(heard: &Heard) -> Result<(), Failed> {
    let Event::MemberUpdate(update) = &heard.event else {
        return Ok(());
    };
    let guild_id = update.guild_id.to_string();
    let settings = Settings::of_server(&heard.engine.db, &guild_id).await?;
    let settings = settings.filter(|settings| settings.nick_mod_on_update);
    let Some(settings) = settings else {
        return Ok(());
    };
    let Some(member) = update.as_described() else {
        return Err(Failed::Undelivered("membre modifié illisible"));
    };
    look_at(heard, &guild_id, &member, settings).await
}

async fn look_at(
    heard: &Heard,
    guild_id: &str,
    member: &Member,
    settings: Settings,
) -> Result<(), Failed> {
    let is_left_alone = member.user.bot || is_replacement(member.shown_name());
    if is_left_alone || !settings.auto_nickname_moderation_enabled {
        return Ok(());
    }
    let db = &heard.engine.db;
    let rules = Rules::with(db, guild_id, settings).await?;
    if !rules.refuse(member) || !BotReach::on(guild_id).await?.may_rename(member) {
        return Ok(());
    }
    let server = server::server(guild_id).await?;
    let Some(server) = (*server).as_ref() else {
        return Ok(());
    };
    let place = Place {
        db,
        guild_id,
        server,
        log_channel_id: rules.settings.log_channel_id.as_deref(),
        lang: language::spoken_on(db, guild_id).await,
    };
    Ok(place.replace(member, &AT_ONCE).await?)
}
