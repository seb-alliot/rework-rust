//! The life of a channel, from what happens on Discord: opened from a generator, entered,
//! left, closed once empty, and found again when the bot starts.
pub mod closing;
mod opening;
pub mod taking_up;

use runique::prelude::{AEngine, DbErr, EntityTrait, QuerySelect, tracing};
use twilight_model::{
    channel::ChannelType,
    gateway::{event::Event, payload::incoming::GuildCreate},
};

use base_discord::{DiscordError, Refusal};
use discord_shared::{
    failures::Failed, language::said, module::Heard, servers::is_served_here, voice,
};
use entities_servers::temp_voice_channel;
use guild_temp_voice::{generators, open, settings::ServerSettings};

use crate::{
    around::{Around, now_in_ms},
    ownership,
    panel::refresh,
    sub_panels::kept,
    turns,
    writing::{category, presence},
};

pub fn of_discord(error: DiscordError) -> Failed {
    Refusal::from(error).into()
}

/// The bot starts, comes back after an outage, or enters a server.
pub async fn on_server_found(heard: &Heard) -> Result<(), Failed> {
    if let (Some(guild_id), Event::GuildCreate(found)) = (&heard.guild_id, &heard.event)
        && matches!(**found, GuildCreate::Available(_))
    {
        taking_up::again(&heard.engine, guild_id).await;
    }
    Ok(())
}

/// The bot left the server. One that is only unreachable keeps its channels.
pub async fn on_server_left(heard: &Heard) -> Result<(), Failed> {
    if let (Some(guild_id), Event::GuildDelete(left)) = (&heard.guild_id, &heard.event)
        && left.unavailable != Some(true)
    {
        taking_up::forget(guild_id);
        for channel_id in open::ids_of(guild_id) {
            open::forget(&channel_id);
            closing::forget_panels(&channel_id);
        }
    }
    Ok(())
}

pub async fn on_voice(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::VoiceStateUpdate(state)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let engine = &heard.engine;
    let settings = ServerSettings::read(engine, guild_id).await;
    let Some(settings) = settings.filter(|settings| settings.temp_voice_enabled) else {
        return Ok(());
    };
    if !taking_up::make_sure(engine, guild_id).await || !voice::is_known(guild_id) {
        return Ok(());
    }

    let member_id = state.user_id.to_string();
    let entered = state.channel_id.map(|id| id.to_string());
    let has_moved = entered != heard.voice_before;
    // Not told of someone who left the server: the channel they were in may be empty.
    let member = state.member.as_ref();
    let is_bot = member.is_some_and(|member| member.user.bot);
    if let Some(channel_id) = entered.as_deref().filter(|_| !is_bot) {
        let generators = generators::of_server(&settings, guild_id);
        let generator = generators.iter().find(|one| one.channel_id == channel_id);
        // Without a channel of their own, they still left the one they come from.
        if let (Some(generator), Some(member)) = (generator, member)
            && let Err(failure) = opening::enter(engine, guild_id, member, generator).await
        {
            tracing::error!(%failure, guild_id, member_id, "salon vocal temporaire non ouvert");
        }
        if has_moved && open::is_open(channel_id) {
            on_entrance(engine, guild_id, channel_id, &member_id).await;
        }
    }
    // Someone who comes from a temporary channel may leave it empty, even for a generator.
    if let Some(channel_id) = heard.voice_before.as_deref().filter(|_| has_moved)
        && open::is_open(channel_id)
        && !closing::close_if_empty(engine, guild_id, channel_id).await?
        && !is_bot
    {
        on_exit(engine, guild_id, channel_id, &member_id).await;
    }
    Ok(())
}

fn is_in(guild_id: &str, channel_id: &str, member_id: &str) -> bool {
    voice::place_of(guild_id, member_id).as_deref() == Some(channel_id)
}

async fn on_entrance(engine: &AEngine, guild_id: &str, channel_id: &str, member_id: &str) {
    if is_in(guild_id, channel_id, member_id) {
        let is_owner = open::change(channel_id, |open| {
            let is_owner = open.owner_id == member_id;
            if is_owner {
                open.owner_left_at = None;
            }
            is_owner
        });
        if is_owner == Some(true) {
            ownership::owner_is_back(engine, guild_id, channel_id, member_id).await;
        }
    }
    presence::settle(guild_id, channel_id, member_id).await;
    refresh::soon(engine, guild_id, channel_id);
}

async fn on_exit(engine: &AEngine, guild_id: &str, channel_id: &str, member_id: &str) {
    let mut has_owner_left = false;
    if !is_in(guild_id, channel_id, member_id) {
        let is_owner = open::change(channel_id, |open| {
            let is_owner = open.owner_id == member_id;
            if is_owner {
                open.owner_left_at = Some(now_in_ms());
            }
            is_owner
        });
        has_owner_left = is_owner == Some(true);
        kept::forget(channel_id, member_id);
    }
    presence::settle(guild_id, channel_id, member_id).await;
    if has_owner_left {
        ownership::owner_left(engine, guild_id, channel_id, member_id).await;
    }
    refresh::soon(engine, guild_id, channel_id);
}

/// A category changed: the channels without a mode of their own follow it.
pub async fn on_channel_changed(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::ChannelUpdate(changed)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    if changed.kind != ChannelType::GuildCategory
        || !taking_up::make_sure(&heard.engine, guild_id).await
        || open::ids_of(guild_id).is_empty()
    {
        return Ok(());
    }
    let around = Around::read(&heard.engine, guild_id).await;
    if let Some(around) = around.map_err(of_discord)? {
        category::realign(&around, &changed.id.to_string()).await;
    }
    Ok(())
}

/// A channel removed by hand, or from the dashboard: nothing is kept of it. One the bot
/// closed itself is forgotten already.
pub async fn on_channel_removed(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::ChannelDelete(removed)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let engine = &heard.engine;
    if removed.kind != ChannelType::GuildVoice || !taking_up::make_sure(engine, guild_id).await {
        return Ok(());
    }
    let channel_id = removed.id.to_string();
    let _turn = turns::wait_for_channel(&channel_id).await;
    let Some(open) = open::read(&channel_id) else {
        return Ok(());
    };
    let category_id = removed.parent_id.map(|id| id.to_string());
    ownership::channel_is_gone(engine, guild_id, &channel_id, category_id.as_deref());
    closing::forget(engine, &channel_id).await;
    let around = Around::read(engine, guild_id).await;
    if let Some(around) = around.map_err(of_discord)? {
        let gone = closing::Gone {
            channel_id: &channel_id,
            category_id: category_id.as_deref(),
            owner_id: Some(&open.owner_id),
        };
        let why = said(around.lang, "log_tempvoice_delete_gone");
        closing::note(&around, gone, why).await;
    }
    Ok(())
}

/// Every five minutes: a change of category the bot missed. It also finds again the
/// channels of the servers this bot has just taken over.
pub async fn realign_all(engine: &AEngine) -> Result<(), Failed> {
    let guild_ids = servers_with_channels(engine).await?;
    for guild_id in guild_ids {
        if !is_served_here(&guild_id) || !taking_up::make_sure(engine, &guild_id).await {
            continue;
        }
        match Around::read(engine, &guild_id).await {
            Ok(Some(around)) => category::realign_server(&around).await,
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(%error, guild_id, "vocaux temporaires non réalignés sur leur catégorie");
            }
        }
    }
    Ok(())
}

async fn servers_with_channels(engine: &AEngine) -> Result<Vec<String>, DbErr> {
    temp_voice_channel::Entity::find()
        .select_only()
        .column(temp_voice_channel::Column::GuildId)
        .distinct()
        .into_tuple()
        .all(&engine.db)
        .await
}
