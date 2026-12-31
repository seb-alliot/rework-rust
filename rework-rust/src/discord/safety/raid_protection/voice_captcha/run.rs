//! The bot serves the line of a server: it enters the channel, takes the members one by
//! one, and leaves once nobody has come for a while.
// Bot: voiceCaptchaService.ts, `runQueue` and `drainQueueToImage`.
use std::time::Instant;

use runique::{prelude::*, tokio::time::sleep};

use super::{as_picture, line, room, turn};
use crate::captcha::Captcha;
use discord_shared::voices::voice_connection::{self, NoVoice};
use entities_protection::raid_protection_config::Model as Settings;

/// Coming back for each member of a wave would take longer than staying.
const STAYS_IDLE: Duration = Duration::from_secs(30);
const LOOKS_EVERY: Duration = Duration::from_millis(500);

/// Serves the line, unless it is being served.
pub fn begin(captcha: &Captcha<'_>) {
    let guild_id = captcha.guild_id().to_string();
    if !line::begin_service(&guild_id) {
        return;
    }
    let served = serve(captcha.engine.clone(), captcha.settings.clone());
    tokio::spawn(async move {
        if let Err(error) = tokio::spawn(served).await {
            tracing::error!(%error, guild_id, "file du captcha vocal interrompue");
            // Or nobody would serve this line again.
            line::forget(&guild_id);
        }
    });
}

async fn serve(engine: AEngine, settings: Settings) {
    let captcha = Captcha::of(&engine, &settings).await;
    loop {
        serve_once(&captcha).await;
        if line::end_service(captcha.guild_id()) {
            return;
        }
    }
}

/// From an entry of the bot to its exit. Somebody was served, or nobody waits any more:
/// called again and again, it comes to an end.
async fn serve_once(captcha: &Captcha<'_>) {
    let guild_id = captcha.guild_id();
    let channel_id = match room::usable(captcha).await {
        Ok(channel_id) => channel_id,
        Err(reason) => {
            tracing::warn!(guild_id, reason, "file du captcha vocal abandonnée");
            return show_pictures(captcha).await;
        }
    };
    let mut voice = match voice_connection::join(guild_id, channel_id).await {
        Ok(voice) => voice,
        // No time is left for them: they have the picture after the next start.
        Err(NoVoice::Stopping) => {
            line::empty(guild_id);
            return;
        }
        Err(error) => {
            tracing::error!(%error, guild_id, channel_id, "captcha vocal sans voix");
            return show_pictures(captcha).await;
        }
    };
    let mut last_served = Instant::now();
    let mut has_served = false;
    while !voice.is_lost() {
        let Some(user_id) = line::first(guild_id) else {
            if last_served.elapsed() >= STAYS_IDLE {
                return;
            }
            sleep(LOOKS_EVERY).await;
            continue;
        };
        turn::take(captcha, &mut voice, channel_id, &user_id).await;
        last_served = Instant::now();
        has_served = true;
    }
    // Put out as soon as it enters, the bot would come back without end.
    if !has_served {
        show_pictures(captcha).await;
    }
}

/// To all those who wait.
async fn show_pictures(captcha: &Captcha<'_>) {
    for user_id in line::empty(captcha.guild_id()) {
        as_picture::show_to(captcha, &user_id).await;
    }
}
