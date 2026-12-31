//! A brutal stop in the middle of a turn leaves the channel open to its member, who would
//! hear the codes of the others: all is closed again when the bot takes the module.
// Bot: voiceCaptchaService.ts, `sweepStaleOverwrites`.
use std::sync::atomic::{AtomicU32, Ordering};

use runique::prelude::*;

use super::{line, room};
use crate::{
    RAID_PROTECTION,
    captcha::{Captcha, chosen, sessions},
    refused,
};
use base_discord::server_content::server;
use discord_shared::{failures::Failed, owner, servers::is_still_served, voice};
use entities_protection::{
    captcha_session,
    raid_protection_config::{Entity, Model as Settings},
};

const REASON: &str = "x9_vcaptcha_reason_startup_cleanup";

/// Once each time this bot takes the module.
pub async fn close_once(engine: &AEngine) -> Result<(), Failed> {
    static CLOSED: AtomicU32 = AtomicU32::new(0);

    let times = owner::times_taken(RAID_PROTECTION);
    if CLOSED.load(Ordering::Relaxed) == times {
        return Ok(());
    }
    let spoken = search!(Entity =>
        CaptchaMode eq sessions::VOICE, CaptchaVoiceChannelId not_null)
    .all(&engine.db)
    .await?;
    CLOSED.store(times, Ordering::Relaxed);
    for settings in spoken {
        let guild_id = settings.guild_id.as_str();
        if !is_still_served(guild_id).await {
            continue;
        }
        if let Err(failure) = close(engine, &settings).await {
            tracing::error!(%failure, guild_id, "salon du captcha vocal non nettoyé");
        }
    }
    Ok(())
}

async fn close(engine: &AEngine, settings: &Settings) -> Result<(), Failed> {
    const LABEL: &str = "Kotbo (captcha vocal — nettoyage au démarrage)";

    let guild_id = settings.guild_id.as_str();
    let Some(channel_id) = chosen(settings.captcha_voice_channel_id.as_ref()) else {
        return Ok(());
    };
    let server = server::server(guild_id).await.map_err(refused)?;
    let server = server.as_ref().as_ref();
    let Some(channel) = server.and_then(|server| server.channel(channel_id)) else {
        return Ok(());
    };
    let named = channel.named_for(u128::MAX);
    let named: HashSet<String> = named.into_iter().map(|(id, _)| id.to_string()).collect();
    let present = voice::present_in(guild_id, channel_id);
    let captcha = Captcha::of(engine, settings).await;
    // The staff may have let somebody in by hand: only who went through the captcha.
    for user_id in who_went_through(&engine.db, guild_id, &named, &present).await? {
        if line::is_turn_of(guild_id, &user_id) {
            continue;
        }
        if named.contains(&user_id) {
            room::close_to(&captcha, channel_id, &user_id, REASON).await;
        }
        if present.contains(&user_id) {
            room::put_out(&captcha, &user_id, REASON, LABEL).await;
        }
    }
    Ok(())
}

async fn who_went_through(
    db: &ADb,
    guild_id: &str,
    named: &HashSet<String>,
    present: &HashSet<String>,
) -> Result<Vec<String>, DbErr> {
    use captcha_session::{Column, Entity};

    Entity::find()
        .select_only()
        .column(Column::UserId)
        .distinct()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::UserId.is_in(named.union(present).map(String::as_str)))
        .into_tuple::<String>()
        .all(db)
        .await
}
