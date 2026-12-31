//! The captcha said by the bot in a voice channel. The members wait in a line, and the
//! channel opens to one at a time: nobody hears the code of another. Whatever keeps the
//! bot from speaking gives the picture instead.
// Bot: voiceCaptchaService.ts.
pub mod as_picture;
pub mod buttons;
pub mod challenge;
mod clips;
pub mod entrances;
pub mod leftovers;
pub mod line;
mod notices;
mod room;
mod run;
mod turn;

use runique::prelude::*;

use crate::captcha::{Captcha, chance, journal, sessions};
use clips::Voice;
use discord_shared::checks::failures::Failed;
use entities_protection::{
    captcha_session::{Entity, Model as Session},
    raid_protection_config::Model as Settings,
};
use guild_moderation::bot_texts::said;

const CODE_LENGTH: usize = 5;

/// For the member called to enter the channel.
const TO_ENTER: Duration = Duration::from_secs(45);
/// What they really take.
const USUAL_ENTRY: Duration = Duration::from_secs(8);
/// For them to settle down before the bot speaks.
const TO_SETTLE: Duration = Duration::from_secs(2);
/// Between two symbols: never the same, or a recording would be cut up by a machine.
const SHORTEST_GAP: u32 = 180;
const LONGEST_GAP: u32 = 420;
/// The bot is silent before it closes the channel.
const TO_END: Duration = Duration::from_secs(2);
/// To ask for the code again without leaving the channel, when nobody waits behind.
const TO_ASK_AGAIN: Duration = Duration::from_secs(15);
const BETWEEN_MEMBERS: Duration = Duration::from_millis(500);

/// A code any of the voices can say.
pub fn new_code() -> Result<String, Failed> {
    chance::code(clips::SYMBOLS, CODE_LENGTH)
}

/// Whether who arrives now is sent to the voice. What keeps the bot from speaking is told
/// to the staff, and never holds the member back.
pub async fn can_take_one(captcha: &Captcha<'_>) -> bool {
    if captcha.settings.captcha_mode != sessions::VOICE {
        return false;
    }
    if let Err(reason) = room::usable(captcha).await {
        let values = [("reason", reason.as_str())];
        let problem = said(captcha.lang, "x7_captcha_voice_unusable", &values);
        journal::report(captcha, problem).await;
        return false;
    }
    // One at a time: past it, the wait would last longer than the challenge.
    let guild_id = captcha.guild_id();
    let has_room = line::length(guild_id) < most_waiting(captcha.settings);
    if !has_room {
        tracing::info!(guild_id, "file du captcha vocal pleine, image envoyée");
    }
    has_room
}

fn most_waiting(settings: &Settings) -> usize {
    usize::try_from(settings.captcha_voice_queue_limit).unwrap_or(0)
}

/// How long a member takes, to tell the next ones how long they wait.
fn time_of_a_turn(settings: &Settings) -> Duration {
    let gap = Duration::from_millis(u64::from(SHORTEST_GAP.midpoint(LONGEST_GAP)));
    let speech = (Voice::of(settings).time_of_symbol() + gap) * CODE_LENGTH as u32;
    USUAL_ENTRY + TO_SETTLE + speech + TO_END + BETWEEN_MEMBERS
}

/// In whole seconds, for `waiting` members.
fn wait_behind(settings: &Settings, waiting: usize) -> u64 {
    let waiting = u32::try_from(waiting).unwrap_or(u32::MAX);
    let wait = time_of_a_turn(settings).saturating_mul(waiting);
    wait.as_millis().div_ceil(1000) as u64
}

/// The challenge the member has to hear. One turned into a picture isn't said any more.
async fn to_hear(captcha: &Captcha<'_>, user_id: &str) -> Result<Option<Session>, DbErr> {
    let guild_id = captcha.guild_id();
    search!(Entity =>
        GuildId eq guild_id, UserId eq user_id, Status eq sessions::PENDING,
        Mode eq sessions::VOICE, desc CreatedAt)
    .first(captcha.db())
    .await
}
