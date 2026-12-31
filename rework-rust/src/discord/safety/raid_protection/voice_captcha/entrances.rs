//! Who enters the voice channel of the captcha out of turn is taken out of it: the codes of
//! the others are safe even where the rules of the channel are wrong. The staff comes and
//! goes.
// Bot: voiceCaptchaService.ts, `handleVoiceStateUpdate`.
use twilight_model::gateway::event::Event;

use super::{line, room};
use crate::{
    captcha::{Captcha, chosen, decision::is_in_force, sessions},
    settings,
};
use discord_shared::{checks::failures::Failed, module::Heard};
use entities_protection::raid_protection_config::Model as Settings;

pub async fn on_move(heard: &Heard) -> Result<(), Failed> {
    const LABEL: &str = "Kotbo (captcha vocal — ce n'est pas son tour)";

    let Event::VoiceStateUpdate(state) = &heard.event else {
        return Ok(());
    };
    let (Some(guild_id), Some(member), Some(channel_id)) =
        (&heard.guild_id, &state.member, state.channel_id)
    else {
        return Ok(());
    };
    let channel_id = channel_id.to_string();
    if member.user.bot || heard.voice_before.as_ref() == Some(&channel_id) {
        return Ok(());
    }
    let settings = settings::recent(&heard.engine.db, guild_id).await?;
    let is_captcha = |settings: &&Settings| {
        settings.captcha_mode == sessions::VOICE
            && settings.captcha_voice_channel_id.as_ref() == Some(&channel_id)
            && is_in_force(settings)
    };
    let Some(settings) = (*settings).as_ref().filter(is_captcha) else {
        return Ok(());
    };
    let user_id = state.user_id.to_string();
    if line::is_turn_of(guild_id, &user_id) {
        return Ok(());
    }
    let Some(role_id) = chosen(settings.captcha_unverified_role_id.as_ref()) else {
        return Ok(());
    };
    if member.roles.iter().any(|role| role.to_string() == role_id) {
        let captcha = Captcha::of(&heard.engine, settings).await;
        room::put_out(
            &captcha,
            &user_id,
            "x9_vcaptcha_reason_not_your_turn",
            LABEL,
        )
        .await;
    }
    Ok(())
}
